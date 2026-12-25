//! Reads the header of a GGUF model: what it is for, what it calls itself and
//! which languages it knows. Nothing in the file is run or loaded here.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek};
use std::path::Path;

const MAGIC: &[u8; 4] = b"GGUF";
const MAX_ENTRIES: u64 = 10_000;
const MAX_TEXT: u64 = 64 * 1024;
/// Speech-to-text families transcribe.cpp runs. The same format also holds
/// voice detectors, speaker models and parts of models.
const SPEECH: [&str; 14] = [
    "whisper",
    "parakeet",
    "cohere",
    "qwen3_asr",
    "canary",
    "moonshine",
    "sensevoice",
    "gigaam",
    "voxtral",
    "granite_speech",
    "granite_nle",
    "funasr",
    "medasr",
    "moss",
];

/// Families of llama.cpp that write text. Exact names, because helpers such as
/// "gemma4-assistant" and "gemma-embedding" are called almost the same.
const LANGUAGE: [&str; 45] = [
    "llama",
    "llama4",
    "gemma",
    "gemma2",
    "gemma3",
    "gemma3n",
    "gemma4",
    "qwen2",
    "qwen2moe",
    "qwen2vl",
    "qwen3",
    "qwen3moe",
    "qwen3next",
    "qwen3vl",
    "qwen3vlmoe",
    "qwen35",
    "qwen35moe",
    "mistral3",
    "mistral4",
    "granite",
    "granitemoe",
    "granitehybrid",
    "phi2",
    "phi3",
    "phimoe",
    "command-r",
    "cohere2",
    "cohere2moe",
    "nemotron",
    "nemotron_h",
    "nemotron_h_moe",
    "olmo2",
    "olmoe",
    "exaone",
    "exaone4",
    "glm4",
    "glm4moe",
    "falcon-h1",
    "smollm3",
    "lfm2",
    "lfm2moe",
    "minicpm",
    "minicpm3",
    "bailingmoe2",
    "gpt-oss",
];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Kind {
    #[default]
    Speech,
    Language,
}

#[derive(Debug, Default, PartialEq)]
pub struct Model {
    pub kind: Kind,
    pub name: String,
    pub maker: String,
    pub license: String,
    /// Without regions, for example "en".
    pub languages: Vec<String>,
}

/// One tensor of a file.
pub struct Tensor {
    pub name: String,
    pub shape: Vec<u64>,
    /// ggml's number for the way it is stored.
    pub kind: u32,
    /// Where it begins in the file.
    pub at: u64,
}

/// Every tensor in the order of the file. `None` when it is not a file of
/// this format, or not a sensible one.
pub fn tensors(path: &Path) -> io::Result<Option<Vec<Tensor>>> {
    let mut input = BufReader::new(File::open(path)?);
    let result = (|| {
        if &bytes::<4>(&mut input)? != MAGIC || u32(&mut input)? != 3 {
            return Err(invalid());
        }
        let (count, entries) = (u64(&mut input)?, u64(&mut input)?);
        if count > 100_000 || entries > MAX_ENTRIES {
            return Err(invalid());
        }
        for _ in 0..entries {
            text(&mut input)?;
            let kind = u32(&mut input)?;
            skip_value(&mut input, kind)?;
        }
        let mut all = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let name = text(&mut input)?;
            let dimensions = u32(&mut input)?;
            if dimensions > 4 {
                return Err(invalid());
            }
            let shape = (0..dimensions)
                .map(|_| u64(&mut input))
                .collect::<io::Result<_>>()?;
            all.push(Tensor {
                name,
                shape,
                kind: u32(&mut input)?,
                at: u64(&mut input)?,
            });
        }
        // Files with another alignment say so; ours do not.
        let data = input.stream_position()?.next_multiple_of(32);
        for tensor in &mut all {
            tensor.at = tensor.at.checked_add(data).ok_or_else(invalid)?;
        }
        Ok(all)
    })();
    match result {
        Ok(all) => Ok(Some(all)),
        Err(e) if is_format_error(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

fn is_format_error(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData
    )
}

/// `None` when the file is not a complete model of either kind.
pub fn inspect(path: &Path) -> io::Result<Option<Model>> {
    let file = File::open(path)?;
    let length = file.metadata()?.len();
    match read(&mut BufReader::new(file), length) {
        Err(e) if is_format_error(&e) => Ok(None),
        other => other,
    }
}

fn read(input: &mut (impl Read + Seek), length: u64) -> io::Result<Option<Model>> {
    if &bytes::<4>(input)? != MAGIC || !(2..=3).contains(&u32(input)?) {
        return Ok(None);
    }
    let (tensors, entries) = (u64(input)?, u64(input)?);
    if !(1..=100_000).contains(&tensors) || entries > MAX_ENTRIES {
        return Ok(None);
    }
    let mut found = Model::default();
    let (mut family, mut alignment, mut parts) = (String::new(), 32, 1);
    let (mut hears, mut converses) = (false, false);
    for _ in 0..entries {
        let key = text(input)?;
        let kind = u32(input)?;
        match (key.as_str(), kind) {
            ("general.architecture", 8) => family = text(input)?,
            ("general.name", 8) => found.name = text(input)?,
            ("general.organization", 8) => found.maker = text(input)?,
            ("general.license.name", 8) => found.license = text(input)?,
            ("general.license", 8) if found.license.is_empty() => found.license = text(input)?,
            ("general.alignment", 4) => alignment = u32(input)?.into(),
            ("general.languages", 9) => found.languages = texts(input)?,
            ("split.count", 2) => parts = u16::from_le_bytes(bytes(input)?),
            _ => {
                hears |= key == "stt.variant";
                // Without it a model only continues text and follows nothing.
                converses |= key == "tokenizer.chat_template";
                skip_value(input, kind)?;
            }
        }
    }
    found.kind = if hears && SPEECH.iter().any(|f| family.starts_with(f)) {
        Kind::Speech
    } else if converses && parts <= 1 && LANGUAGE.contains(&family.as_str()) {
        Kind::Language
    } else {
        return Ok(None);
    };

    // An unfinished download has a good beginning and no end.
    let mut last = 0;
    for _ in 0..tensors {
        text(input)?;
        let dimensions = u32(input)?;
        if !(1..=4).contains(&dimensions) {
            return Ok(None);
        }
        skip(input, u64::from(dimensions) * 8 + 4)?;
        last = last.max(u64(input)?);
    }
    let alignment = alignment.clamp(1, 1 << 16);
    let data = input.stream_position()?.div_ceil(alignment) * alignment;
    if data.checked_add(last).is_none_or(|end| end >= length) {
        return Ok(None);
    }

    let base = |l: &String| {
        let short = l.split(['-', '_']).next().unwrap_or_default();
        short.to_ascii_lowercase()
    };
    let mut languages: Vec<String> = found.languages.iter().map(base).collect();
    languages.retain(|l| (2..=3).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_lowercase()));
    languages.sort();
    languages.dedup();
    found.languages = languages;
    Ok(Some(found))
}

fn skip_value(input: &mut (impl Read + Seek), kind: u32) -> io::Result<()> {
    match kind {
        8 => {
            let size = u64(input)?;
            skip(input, size)
        }
        9 => {
            let (kind, count) = (u32(input)?, u64(input)?);
            match kind {
                8 => (0..count).try_for_each(|_| {
                    let size = u64(input)?;
                    skip(input, size)
                }),
                9 => Err(invalid()),
                _ => skip(input, count.checked_mul(width(kind)?).ok_or_else(invalid)?),
            }
        }
        _ => skip(input, width(kind)?),
    }
}

fn width(kind: u32) -> io::Result<u64> {
    Ok(match kind {
        0 | 1 | 7 => 1,
        2 | 3 => 2,
        4..=6 => 4,
        10..=12 => 8,
        _ => return Err(invalid()),
    })
}

fn texts(input: &mut (impl Read + Seek)) -> io::Result<Vec<String>> {
    let (kind, count) = (u32(input)?, u64(input)?);
    if kind != 8 || count > 1000 {
        return Err(invalid());
    }
    (0..count).map(|_| text(input)).collect()
}

fn text(input: &mut impl Read) -> io::Result<String> {
    let size = u64(input)?;
    if size > MAX_TEXT {
        return Err(invalid());
    }
    let mut buffer = vec![0; size as usize];
    input.read_exact(&mut buffer)?;
    String::from_utf8(buffer).map_err(|_| invalid())
}

fn skip(input: &mut impl Seek, count: u64) -> io::Result<()> {
    let count = i64::try_from(count).map_err(|_| invalid())?;
    // Unlike `seek` this keeps the buffer. A vocabulary has 250,000 words.
    input.seek_relative(count)
}

fn bytes<const N: usize>(input: &mut impl Read) -> io::Result<[u8; N]> {
    let mut buffer = [0; N];
    input.read_exact(&mut buffer)?;
    Ok(buffer)
}

fn u32(input: &mut impl Read) -> io::Result<u32> {
    bytes(input).map(u32::from_le_bytes)
}

fn u64(input: &mut impl Read) -> io::Result<u64> {
    bytes(input).map(u64::from_le_bytes)
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn put(out: &mut Vec<u8>, text: &str) {
        out.extend((text.len() as u64).to_le_bytes());
        out.extend(text.as_bytes());
    }

    /// A header with one tensor of 32 bytes.
    pub fn sample(family: &str, name: &str, languages: &[&str]) -> Vec<u8> {
        with_key(family, name, languages, "stt.variant")
    }

    pub fn language_model(family: &str, name: &str) -> Vec<u8> {
        with_key(family, name, &["en"], "tokenizer.chat_template")
    }

    fn with_key(family: &str, name: &str, languages: &[&str], key: &str) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend(3u32.to_le_bytes());
        out.extend(1u64.to_le_bytes());
        out.extend(5u64.to_le_bytes());
        for (key, value) in [
            ("general.architecture", family),
            ("general.name", name),
            (key, "any"),
        ] {
            put(&mut out, key);
            out.extend(8u32.to_le_bytes());
            put(&mut out, value);
        }
        put(&mut out, "general.languages");
        out.extend(9u32.to_le_bytes());
        out.extend(8u32.to_le_bytes());
        out.extend((languages.len() as u64).to_le_bytes());
        languages.iter().for_each(|l| put(&mut out, l));
        put(&mut out, "some.numbers");
        out.extend(9u32.to_le_bytes());
        out.extend(4u32.to_le_bytes());
        out.extend(2u64.to_le_bytes());
        out.extend([0; 8]);

        put(&mut out, "weight");
        out.extend(1u32.to_le_bytes());
        out.extend(8u64.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend(0u64.to_le_bytes());
        out.resize(out.len().div_ceil(32) * 32 + 32, 0);
        out
    }

    fn check(data: &[u8]) -> Option<Model> {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), data).unwrap();
        inspect(file.path()).unwrap()
    }

    #[test]
    fn reads_the_name_and_languages_of_known_kinds_only() {
        let found = check(&sample("whisper", "Whisper X", &["en-US", "en-GB", "hi"])).unwrap();
        assert_eq!(found.name, "Whisper X");
        assert_eq!(found.languages, ["en", "hi"]);
        assert_eq!(check(&sample("llama", "Chat", &["en"])), None);
        assert_eq!(check(&sample("silero_vad", "Detector", &[])), None);

        assert_eq!(found.kind, Kind::Speech);
        let chat = check(&language_model("qwen35", "Qwen")).unwrap();
        assert_eq!((chat.kind, chat.name.as_str()), (Kind::Language, "Qwen"));
        for other in ["clip", "gemma4-assistant", "gemma-embedding", "whisper"] {
            assert_eq!(check(&language_model(other, "Part")), None, "{other}");
        }
    }

    #[test]
    fn refuses_unfinished_and_damaged_files() {
        let good = sample("parakeet", "P", &["en"]);
        assert!(check(&good).is_some());
        assert_eq!(check(&good[..good.len() - 32]), None, "no weights yet");
        for end in [0, 3, 10, 30, 90, good.len() / 2] {
            assert_eq!(check(&good[..end]), None, "cut at {end}");
        }
        let mut absurd = good;
        absurd[24..32].copy_from_slice(&u64::MAX.to_le_bytes());
        assert_eq!(check(&absurd), None);
        assert_eq!(check(b"#!/bin/sh\n"), None);
    }
}
