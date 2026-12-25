//! Rewrites a Parakeet model from the file format of newer whisper.cpp
//! versions into the one transcribe.cpp reads. Both hold the same tensors with
//! the same numbers in the same order; only the names and the description
//! around them differ. So nothing is computed: every tensor is copied as it
//! is, and compared with its source afterwards.

use super::files::storage;
use super::gguf;
use md_types::{AppError, CancelToken, ErrorCode, Result};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

const MAGIC: u32 = 0x6767_6d6c;
/// ggml's numbers for the two kinds of tensors in these files.
const F32: u32 = 0;
const Q8_0: u32 = 8;
const ALIGNMENT: u64 = 32;
const BLOCK: usize = 1 << 20;

/// The numbers at the start of the file, in their order.
struct Shape {
    words: u64,
    positions: u32,
    width: u64,
    heads: u64,
    layers: u32,
    mels: u32,
    fft: u32,
    subsampling: u32,
    channels: u64,
    kernel: u64,
    memory: u64,
    memory_layers: u32,
    durations: Vec<i32>,
    most_symbols: u32,
}

struct Tensor {
    shape: Vec<u64>,
    kind: u32,
    at: u64,
    bytes: u64,
}

struct Source {
    shape: Shape,
    words: Vec<String>,
    tensors: HashMap<String, Tensor>,
}

/// One tensor under its new name.
struct Wanted {
    from: String,
    to: String,
    /// As transcribe.cpp expects it, the fastest dimension first.
    shape: Vec<u64>,
    /// Only the large matrices may be stored in eight bits.
    matrix: bool,
}

/// Writes `target`, which must not exist yet. The caller removes it when this
/// fails or is cancelled.
pub fn convert(
    source: &Path,
    target: &Path,
    name: &str,
    languages: &[String],
    cancel: &CancelToken,
) -> Result<()> {
    let file = File::open(source).map_err(storage)?;
    let length = file.metadata().map_err(storage)?.len();
    let mut input = BufReader::new(file);
    let found = read(&mut input, length).map_err(|e| match e.kind() {
        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => unlike(),
        _ => storage(e),
    })?;
    let wanted = wanted(&found.shape);
    let tensors = pair(&found, &wanted).ok_or_else(unlike)?;

    let mut out = BufWriter::new(File::create_new(target).map_err(storage)?);
    let header = header(&found, name, languages, &tensors);
    out.write_all(&header).map_err(storage)?;
    let mut buffer = vec![0; BLOCK];
    for (_, tensor) in &tensors {
        input.seek(SeekFrom::Start(tensor.at)).map_err(storage)?;
        let mut left = tensor.bytes as usize;
        while left > 0 {
            cancel.check()?;
            let part = &mut buffer[..left.min(BLOCK)];
            input.read_exact(part).map_err(storage)?;
            out.write_all(part).map_err(storage)?;
            left -= part.len();
        }
        let gap = tensor.bytes.next_multiple_of(ALIGNMENT) - tensor.bytes;
        out.write_all(&vec![0; gap as usize]).map_err(storage)?;
    }
    out.into_inner()
        .map_err(|e| storage(e.into_error()))?
        .sync_all()
        .map_err(storage)?;
    compare(&mut input, &tensors, target, cancel)
}

fn unlike() -> AppError {
    AppError::new(
        ErrorCode::ModelIncompatible,
        "This Parakeet file is not built as expected",
    )
    .with_action("Download the listed Parakeet model instead")
}

/// Reads the new file on its own terms and compares every tensor with the
/// one it was copied from.
fn compare(
    source: &mut (impl Read + Seek),
    tensors: &[(&Wanted, &Tensor)],
    target: &Path,
    cancel: &CancelToken,
) -> Result<()> {
    let different = || {
        AppError::new(
            ErrorCode::ModelCorrupted,
            "The model could not be converted without a mistake",
        )
        .with_action("Try again, or download the listed Parakeet model instead")
    };
    let written = gguf::tensors(target)
        .map_err(storage)?
        .filter(|all| all.len() == tensors.len())
        .ok_or_else(different)?;
    let mut copy = File::open(target).map_err(storage)?;
    let (mut left, mut right) = (vec![0; BLOCK], vec![0; BLOCK]);
    for (now, (wanted, tensor)) in written.iter().zip(tensors) {
        if now.name != wanted.to || now.shape != wanted.shape || now.kind != tensor.kind {
            return Err(different());
        }
        source.seek(SeekFrom::Start(tensor.at)).map_err(storage)?;
        copy.seek(SeekFrom::Start(now.at)).map_err(storage)?;
        let mut rest = tensor.bytes as usize;
        while rest > 0 {
            cancel.check()?;
            let size = rest.min(BLOCK);
            source.read_exact(&mut left[..size]).map_err(storage)?;
            copy.read_exact(&mut right[..size]).map_err(storage)?;
            if left[..size] != right[..size] {
                return Err(different());
            }
            rest -= size;
        }
    }
    Ok(())
}

/// Every wanted tensor with its source. None if one is missing, has another
/// shape or kind, or if there is one more that would be left out.
fn pair<'a>(found: &'a Source, wanted: &'a [Wanted]) -> Option<Vec<(&'a Wanted, &'a Tensor)>> {
    // A single-valued dimension says nothing, and the two formats differ in
    // where they write one.
    let plain = |shape: &[u64]| -> Vec<u64> { shape.iter().copied().filter(|n| *n != 1).collect() };
    // Counts training steps.
    let counter = |name: &&String| name.ends_with(".num_batches_tracked");
    let extra = found.tensors.keys().filter(counter).count();
    if found.tensors.len() - extra != wanted.len() {
        return None;
    }
    wanted
        .iter()
        .map(|w| {
            let tensor = found.tensors.get(&w.from)?;
            let fits = plain(&tensor.shape) == plain(&w.shape)
                && (tensor.kind == F32 || w.matrix && tensor.kind == Q8_0);
            fits.then_some((w, tensor))
        })
        .collect()
}

fn wanted(s: &Shape) -> Vec<Wanted> {
    let mut all = Vec::new();
    let mut add = |from: String, to: String, shape: &[u64], matrix: bool| {
        all.push(Wanted {
            from,
            to,
            shape: shape.to_vec(),
            matrix,
        });
    };
    let (width, inner) = (s.width, s.width * 4);
    for (index, shape) in [
        (0, [3, 3, 1, s.channels]),
        (2, [3, 3, 1, s.channels]),
        (3, [1, 1, s.channels, s.channels]),
        (5, [3, 3, 1, s.channels]),
        (6, [1, 1, s.channels, s.channels]),
    ] {
        let from = format!("encoder.pre_encode.conv.{index}");
        let to = format!("enc.pre_encode.conv.{index}");
        add(
            format!("{from}.weight"),
            format!("{to}.weight"),
            &shape,
            false,
        );
        add(
            format!("{from}.bias"),
            format!("{to}.bias"),
            &[s.channels],
            false,
        );
    }
    // Three steps that each halve the number of frequencies.
    let bands = u64::from(s.mels).div_ceil(2).div_ceil(2).div_ceil(2);
    let (from, to) = ("encoder.pre_encode.out", "enc.pre_encode.out");
    let shape = [s.channels * bands, width];
    add(
        format!("{from}.weight"),
        format!("{to}.weight"),
        &shape,
        true,
    );
    add(
        format!("{from}.bias"),
        format!("{to}.bias"),
        &[width],
        false,
    );

    for layer in 0..s.layers {
        let mut part = |from: &str, to: &str, shape: &[u64], matrix| {
            add(
                format!("encoder.layers.{layer}.{from}"),
                format!("enc.blocks.{layer}.{to}"),
                shape,
                matrix,
            );
        };
        for (from, to) in [
            ("norm_feed_forward1", "norm_ff1"),
            ("norm_self_att", "norm_attn"),
            ("norm_conv", "norm_conv"),
            ("norm_feed_forward2", "norm_ff2"),
            ("norm_out", "norm_out"),
            ("conv.batch_norm", "conv.bn"),
        ] {
            for kind in ["weight", "bias"] {
                part(
                    &format!("{from}.{kind}"),
                    &format!("{to}.{kind}"),
                    &[width],
                    false,
                );
            }
        }
        for kind in ["running_mean", "running_var"] {
            let from = format!("conv.batch_norm.{kind}");
            part(&from, &format!("conv.bn.{kind}"), &[width], false);
        }
        for (from, to) in [("feed_forward1", "ff1"), ("feed_forward2", "ff2")] {
            let one = format!("{from}.linear1.weight");
            part(&one, &format!("{to}.linear1.weight"), &[width, inner], true);
            let two = format!("{from}.linear2.weight");
            part(&two, &format!("{to}.linear2.weight"), &[inner, width], true);
        }
        for kind in ["q", "k", "v", "out", "pos"] {
            let from = format!("self_attn.linear_{kind}.weight");
            let to = format!("attn.linear_{kind}.weight");
            part(&from, &to, &[width, width], true);
        }
        for kind in ["pos_bias_u", "pos_bias_v"] {
            let shape = [width / s.heads, s.heads];
            part(
                &format!("self_attn.{kind}"),
                &format!("attn.{kind}"),
                &shape,
                false,
            );
        }
        let (one, two) = ("conv.pointwise_conv1.weight", "conv.pointwise_conv2.weight");
        part(one, "conv.pointwise1.weight", &[width, 2 * width], true);
        part(two, "conv.pointwise2.weight", &[width, width], true);
        let depthwise = "conv.depthwise_conv.weight";
        part(
            depthwise,
            "conv.depthwise.weight",
            &[s.kernel, 1, width],
            false,
        );
    }

    let mut one = |from: &str, to: &str, shape: &[u64], matrix| {
        add(from.into(), to.into(), shape, matrix);
    };
    let (memory, words) = (s.memory, s.words + 1);
    one(
        "decoder.prediction.embed.weight",
        "pred.embed.weight",
        &[memory, words],
        true,
    );
    for layer in 0..s.memory_layers {
        let from = |part: &str| format!("decoder.prediction.dec_rnn.lstm.{part}_l{layer}");
        let to = |part: &str| format!("pred.lstm.{layer}.{part}");
        let gates = 4 * memory;
        one(&from("weight_ih"), &to("Wx"), &[memory, gates], true);
        one(&from("weight_hh"), &to("Wh"), &[memory, gates], true);
        one(&from("bias_h"), &to("bias"), &[gates], false);
    }
    // The joint part is as wide as the memory in every published model. The
    // comparison of shapes notices another one.
    let answers = words + s.durations.len() as u64;
    one(
        "joint.enc.weight",
        "joint.enc.weight",
        &[width, memory],
        true,
    );
    one("joint.enc.bias", "joint.enc.bias", &[memory], false);
    one(
        "joint.pred.weight",
        "joint.pred.weight",
        &[memory, memory],
        true,
    );
    one("joint.pred.bias", "joint.pred.bias", &[memory], false);
    one(
        "joint.joint_net.2.weight",
        "joint.out.weight",
        &[memory, answers],
        true,
    );
    one(
        "joint.joint_net.2.bias",
        "joint.out.bias",
        &[answers],
        false,
    );
    all
}

fn read(input: &mut (impl Read + Seek), length: u64) -> io::Result<Source> {
    if number(input)? != MAGIC {
        return Err(invalid());
    }
    let mut n = [0u32; 15];
    for value in &mut n {
        *value = number(input)?;
    }
    let [words, positions, width, heads, layers, mels, _kind, fft, subsampling, channels, kernel, memory, memory_layers, durations, most_symbols] =
        n;
    let plausible = (1..=100_000).contains(&words)
        && (1..=100_000).contains(&positions)
        && (1..=8192).contains(&width)
        && (1..=128).contains(&heads)
        && width % heads == 0
        && (1..=128).contains(&layers)
        && (1..=512).contains(&mels)
        && (1..=8192).contains(&fft)
        && subsampling == 8
        && (1..=4096).contains(&channels)
        && (1..=99).contains(&kernel)
        && (1..=8192).contains(&memory)
        && (1..=8).contains(&memory_layers)
        && (1..=16).contains(&durations)
        && (1..=100).contains(&most_symbols);
    // transcribe.cpp works out the filters and the window by itself.
    let filters = (number(input)?, number(input)?);
    if !plausible || filters != (mels, fft / 2 + 1) {
        return Err(invalid());
    }
    skip(input, u64::from(mels) * u64::from(filters.1) * 4)?;
    if number(input)? != WINDOW {
        return Err(invalid());
    }
    skip(input, u64::from(WINDOW) * 4)?;
    let durations = (0..durations)
        .map(|_| Ok(number(input)? as i32))
        .collect::<io::Result<_>>()?;
    if number(input)? != words {
        return Err(invalid());
    }
    let list = (0..words)
        .map(|_| {
            let size = number(input)?;
            text(input, size)
        })
        .collect::<io::Result<_>>()?;

    let mut tensors = HashMap::new();
    while input.stream_position()? < length {
        let (dimensions, size, kind) = (number(input)?, number(input)?, number(input)?);
        if dimensions > 4 {
            return Err(invalid());
        }
        let shape: Vec<u64> = (0..dimensions)
            .map(|_| Ok(number(input)?.into()))
            .collect::<io::Result<_>>()?;
        let name = text(input, size)?;
        let bytes = size_of(&shape, kind).ok_or_else(invalid)?;
        let at = input.stream_position()?;
        if at.checked_add(bytes).is_none_or(|end| end > length) {
            return Err(invalid());
        }
        skip(input, bytes)?;
        let tensor = Tensor {
            shape,
            kind,
            at,
            bytes,
        };
        if tensors.insert(name, tensor).is_some() {
            return Err(invalid());
        }
    }
    let shape = Shape {
        words: words.into(),
        positions,
        width: width.into(),
        heads: heads.into(),
        layers,
        mels,
        fft,
        subsampling,
        channels: channels.into(),
        kernel: kernel.into(),
        memory: memory.into(),
        memory_layers,
        durations,
        most_symbols,
    };
    Ok(Source {
        shape,
        words: list,
        tensors,
    })
}

/// 25 ms of sound, the length these models were trained with.
const WINDOW: u32 = 400;

fn size_of(shape: &[u64], kind: u32) -> Option<u64> {
    let count = shape.iter().try_fold(1u64, |all, n| all.checked_mul(*n))?;
    match kind {
        F32 => count.checked_mul(4),
        // 32 numbers in 34 bytes, and each row is whole.
        Q8_0 if shape.first()?.is_multiple_of(32) => (count / 32).checked_mul(34),
        _ => None,
    }
}

fn header(
    source: &Source,
    name: &str,
    languages: &[String],
    tensors: &[(&Wanted, &Tensor)],
) -> Vec<u8> {
    let s = &source.shape;
    let kind = |word: &String| match word.as_str() {
        "<unk>" => 2,
        // Marks for the model itself, which are never shown.
        w if w.starts_with("<|") && w.ends_with("|>") || w == "<pad>" => 3,
        _ => 1,
    };
    let mut out = Description::default();
    out.text("general.architecture", "parakeet");
    out.text("general.name", name);
    out.text("general.organization", "NVIDIA");
    out.text("general.license", "cc-by-4.0");
    out.texts("general.languages", languages);
    out.text("stt.variant", "tdt-0.6b-v3");
    // It recognises the language by itself, but does not say which one.
    out.flag("stt.capability.lang_detect", true);
    out.number("stt.parakeet.encoder.n_layers", s.layers);
    out.number("stt.parakeet.encoder.d_model", s.width as u32);
    out.number("stt.parakeet.encoder.n_heads", s.heads as u32);
    out.number("stt.parakeet.encoder.d_ff", s.width as u32 * 4);
    out.number("stt.parakeet.encoder.conv_kernel", s.kernel as u32);
    out.number("stt.parakeet.encoder.subsampling_factor", s.subsampling);
    out.number(
        "stt.parakeet.encoder.subsampling_channels",
        s.channels as u32,
    );
    out.number("stt.parakeet.encoder.pos_emb_max_len", s.positions);
    // There are no such tensors, which `pair` has checked.
    out.flag("stt.parakeet.encoder.use_bias", false);
    out.flag("stt.parakeet.encoder.xscaling", false);
    out.text("stt.parakeet.head_kind", "tdt");
    out.number("stt.parakeet.predictor.hidden", s.memory as u32);
    out.number("stt.parakeet.predictor.n_layers", s.memory_layers);
    out.number("stt.parakeet.predictor.vocab", s.words as u32 + 1);
    out.number("stt.parakeet.joint.hidden", s.memory as u32);
    let durations = s.durations.len() as u32;
    out.number("stt.parakeet.joint.num_extra_outputs", durations);
    out.text("stt.parakeet.joint.activation", "relu");
    out.integers("stt.parakeet.tdt.durations", &s.durations);
    out.number("stt.parakeet.tdt.max_symbols", s.most_symbols);
    // How NVIDIA prepares the sound for this family.
    out.text("stt.frontend.type", "mel");
    out.number("stt.frontend.num_mels", s.mels);
    out.number("stt.frontend.sample_rate", 16_000);
    out.number("stt.frontend.n_fft", s.fft);
    out.number("stt.frontend.win_length", WINDOW);
    out.number("stt.frontend.hop_length", 160);
    out.text("stt.frontend.window", "hann");
    out.text("stt.frontend.normalize", "per_feature");
    out.fraction("stt.frontend.dither", 0.0);
    out.fraction("stt.frontend.pre_emphasis", 0.97);
    out.fraction("stt.frontend.f_min", 0.0);
    out.fraction("stt.frontend.f_max", 8000.0);
    out.text("tokenizer.ggml.model", "unigram");
    out.texts("tokenizer.ggml.tokens", &source.words);
    let kinds: Vec<i32> = source.words.iter().map(kind).collect();
    out.integers("tokenizer.ggml.token_type", &kinds);
    if let Some(unknown) = kinds.iter().position(|k| *k == 2) {
        out.number("tokenizer.ggml.unknown_token_id", unknown as u32);
    }
    out.number("tokenizer.ggml.blank_token_id", s.words as u32);
    out.finish(tensors)
}

/// The description at the start of a GGUF file.
#[derive(Default)]
struct Description {
    count: u64,
    data: Vec<u8>,
}

impl Description {
    fn write(&mut self, text: &str) {
        self.data.extend((text.len() as u64).to_le_bytes());
        self.data.extend(text.as_bytes());
    }

    fn key(&mut self, key: &str, kind: u32) {
        self.count += 1;
        self.write(key);
        self.data.extend(kind.to_le_bytes());
    }

    fn list(&mut self, key: &str, kind: u32, length: usize) {
        self.key(key, 9);
        self.data.extend(kind.to_le_bytes());
        self.data.extend((length as u64).to_le_bytes());
    }

    fn text(&mut self, key: &str, value: &str) {
        self.key(key, 8);
        self.write(value);
    }

    fn number(&mut self, key: &str, value: u32) {
        self.key(key, 4);
        self.data.extend(value.to_le_bytes());
    }

    fn fraction(&mut self, key: &str, value: f32) {
        self.key(key, 6);
        self.data.extend(value.to_le_bytes());
    }

    fn flag(&mut self, key: &str, value: bool) {
        self.key(key, 7);
        self.data.push(value.into());
    }

    fn texts(&mut self, key: &str, values: &[String]) {
        self.list(key, 8, values.len());
        values.iter().for_each(|v| self.write(v));
    }

    fn integers(&mut self, key: &str, values: &[i32]) {
        self.list(key, 5, values.len());
        values
            .iter()
            .for_each(|v| self.data.extend(v.to_le_bytes()));
    }

    fn finish(mut self, tensors: &[(&Wanted, &Tensor)]) -> Vec<u8> {
        let mut at = 0u64;
        for (wanted, tensor) in tensors {
            self.write(&wanted.to);
            self.data.extend((wanted.shape.len() as u32).to_le_bytes());
            wanted
                .shape
                .iter()
                .for_each(|n| self.data.extend(n.to_le_bytes()));
            self.data.extend(tensor.kind.to_le_bytes());
            self.data.extend(at.to_le_bytes());
            at += tensor.bytes.next_multiple_of(ALIGNMENT);
        }
        let mut out = b"GGUF".to_vec();
        out.extend(3u32.to_le_bytes());
        out.extend((tensors.len() as u64).to_le_bytes());
        out.extend(self.count.to_le_bytes());
        out.append(&mut self.data);
        out.resize(out.len().next_multiple_of(ALIGNMENT as usize), 0);
        out
    }
}

fn number(input: &mut impl Read) -> io::Result<u32> {
    let mut buffer = [0; 4];
    input.read_exact(&mut buffer)?;
    Ok(u32::from_le_bytes(buffer))
}

fn text(input: &mut impl Read, size: u32) -> io::Result<String> {
    if size > 1024 {
        return Err(invalid());
    }
    let mut buffer = vec![0; size as usize];
    input.read_exact(&mut buffer)?;
    String::from_utf8(buffer).map_err(|_| invalid())
}

fn skip(input: &mut impl Seek, count: u64) -> io::Result<()> {
    let count = i64::try_from(count).map_err(|_| invalid())?;
    input.seek_relative(count)
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::fs;

    /// A small model in the source format, with numbers that mean nothing.
    pub fn sample() -> Vec<u8> {
        build(|_, _| true)
    }

    /// Without the tensors `keep` refuses.
    fn build(keep: impl Fn(&str, &mut Vec<u64>) -> bool) -> Vec<u8> {
        let shape = Shape {
            words: 6,
            positions: 5000,
            width: 32,
            heads: 4,
            layers: 2,
            mels: 16,
            fft: 512,
            subsampling: 8,
            channels: 16,
            kernel: 9,
            memory: 32,
            memory_layers: 2,
            durations: vec![0, 1, 2, 3, 4],
            most_symbols: 10,
        };
        let mut out = MAGIC.to_le_bytes().to_vec();
        let mut put = |n: u32| out.extend(n.to_le_bytes());
        for n in [6, 5000, 32, 4, 2, 16, 2007, 512, 8, 16, 9, 32, 2, 5, 10] {
            put(n);
        }
        put(16);
        put(257);
        (0..16 * 257).for_each(|_| put(0));
        put(400);
        (0..400).for_each(|_| put(0));
        (0..5).for_each(&mut put);
        put(6);
        for word in ["<unk>", "<|pnc|>", "7", "\u{2581}a", "b", "ä"] {
            out.extend((word.len() as u32).to_le_bytes());
            out.extend(word.as_bytes());
        }
        let mut add = |name: &str, shape: &[u64], kind: u32, seed: usize| {
            out.extend((shape.len() as u32).to_le_bytes());
            out.extend((name.len() as u32).to_le_bytes());
            out.extend(kind.to_le_bytes());
            shape
                .iter()
                .for_each(|n| out.extend((*n as u32).to_le_bytes()));
            out.extend(name.as_bytes());
            let bytes = size_of(shape, kind).unwrap() as usize;
            let value = |i: usize| (i * 31 + seed * 7) % 251;
            if kind == F32 {
                let small = |i| value(i) as f32 / 2510.0;
                out.extend((0..bytes / 4).flat_map(|i| small(i).to_le_bytes()));
            } else {
                // Each 32 numbers share a factor, here 0.001 in half precision.
                let factor = |i: usize| [0x19, 0x14].get(i % 34).copied();
                out.extend((0..bytes).map(|i| factor(i).unwrap_or(value(i) as u8)));
            }
        };
        for (seed, w) in wanted(&shape).iter().rev().enumerate() {
            let mut shape = w.shape.clone();
            shape.retain(|n| *n != 1);
            if keep(&w.from, &mut shape) {
                add(&w.from, &shape, if w.matrix { Q8_0 } else { F32 }, seed);
            }
        }
        add(
            "encoder.layers.0.conv.batch_norm.num_batches_tracked",
            &[],
            F32,
            0,
        );
        out
    }

    fn converted(data: &[u8]) -> (tempfile::TempDir, Result<()>) {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a.bin");
        fs::write(&source, data).unwrap();
        let target = dir.path().join("a.gguf");
        let result = convert(
            &source,
            &target,
            "Parakeet",
            &["en".into(), "de".into()],
            &CancelToken::default(),
        );
        assert_eq!(
            fs::read(&source).unwrap(),
            data,
            "the source stays as it is"
        );
        (dir, result)
    }

    #[test]
    fn every_tensor_arrives_under_its_new_name() {
        let (dir, result) = converted(&sample());
        result.unwrap();
        let target = dir.path().join("a.gguf");
        let model = gguf::inspect(&target).unwrap().unwrap();
        assert_eq!(model.kind, gguf::Kind::Speech);
        assert_eq!(
            (model.name.as_str(), model.languages.len()),
            ("Parakeet", 2)
        );

        let tensors = gguf::tensors(&target).unwrap().unwrap();
        // 12 before the layers, 28 in each, and 13 behind them.
        assert_eq!(tensors.len(), 12 + 2 * 28 + 13);
        let shape = |name: &str| {
            let tensor = tensors.iter().find(|t| t.name == name).unwrap();
            assert_eq!(tensor.at % ALIGNMENT, 0);
            tensor.shape.clone()
        };
        assert_eq!(shape("enc.pre_encode.out.weight"), [32, 32]);
        assert_eq!(shape("enc.blocks.1.conv.depthwise.weight"), [9, 1, 32]);
        assert_eq!(shape("pred.lstm.1.Wx"), [32, 128]);
        assert_eq!(shape("joint.out.weight"), [32, 12]);
    }

    #[test]
    fn the_same_file_gives_the_same_result() {
        let (a, b) = (converted(&sample()).0, converted(&sample()).0);
        let read = |dir: &tempfile::TempDir| fs::read(dir.path().join("a.gguf")).unwrap();
        assert!(read(&a) == read(&b));
    }

    #[test]
    fn a_file_that_is_built_otherwise_is_refused() {
        let missing = build(|name, _| name != "joint.enc.bias");
        let turned = build(|name, shape| {
            if name == "encoder.layers.0.feed_forward1.linear1.weight" {
                shape.reverse();
            }
            true
        });
        let whole = sample();
        let mut more = whole.clone();
        more.extend_from_slice(
            b"\x01\x00\x00\x00\x05\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00extra1234",
        );
        for data in [&missing, &turned, &more, &whole[..whole.len() - 9].to_vec()] {
            let (dir, result) = converted(data);
            assert_eq!(result.unwrap_err().code, ErrorCode::ModelIncompatible);
            assert!(!dir.path().join("a.gguf").exists(), "nothing was begun");
        }
    }

    #[test]
    fn a_changed_copy_is_noticed() {
        let (dir, result) = converted(&sample());
        result.unwrap();
        let (source, target) = (dir.path().join("a.bin"), dir.path().join("a.gguf"));
        let mut data = fs::read(&target).unwrap();
        // Behind the last tensor there are 16 bytes to fill the space.
        let last = data.len() - 17;
        data[last] ^= 1;
        fs::write(&target, data).unwrap();
        let length = fs::metadata(&source).unwrap().len();
        let mut input = BufReader::new(File::open(&source).unwrap());
        let found = read(&mut input, length).unwrap();
        let wanted = wanted(&found.shape);
        let tensors = pair(&found, &wanted).unwrap();
        let error = compare(&mut input, &tensors, &target, &CancelToken::default()).unwrap_err();
        assert_eq!(error.code, ErrorCode::ModelCorrupted);
    }

    /// Reads only the description of the real file, not its weights:
    /// MD_PARAKEET=<path> cargo test -p md-inference parakeet -- --ignored
    #[test]
    #[ignore = "needs the published file"]
    fn the_published_file_has_every_tensor() {
        let path = std::env::var_os("MD_PARAKEET").expect("MD_PARAKEET");
        let file = File::open(path).unwrap();
        let length = file.metadata().unwrap().len();
        let found = read(&mut BufReader::new(file), length).unwrap();
        let wanted = wanted(&found.shape);
        assert_eq!(pair(&found, &wanted).unwrap().len(), 697);
    }
}
