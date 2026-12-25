//! Structural check of a whisper GGML file before it is accepted. It walks the
//! whole file by its own size fields and never interprets the contents.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

const MAGIC: u32 = 0x6767_6d6c;
const MULTILINGUAL_VOCABULARY: i32 = 51_865;

#[derive(Debug, PartialEq)]
pub struct Whisper {
    pub multilingual: bool,
}

/// A readable name for the files whisper.cpp publishes, such as
/// "ggml-base-q5_1".
pub fn title(stem: &str) -> Option<String> {
    let rest = stem.strip_prefix("ggml-")?;
    let (rest, compact) = match rest.rsplit_once("-q") {
        Some((size, bits)) if bits.starts_with(|c: char| c.is_ascii_digit()) => (size, true),
        _ => (rest, false),
    };
    let (size, english) = match rest.strip_suffix(".en") {
        Some(size) => (size, true),
        None => (rest, false),
    };
    let size = match size {
        "tiny" => "Tiny",
        "base" => "Base",
        "small" => "Small",
        "medium" => "Medium",
        "large-v1" => "Large v1",
        "large-v2" => "Large v2",
        "large-v3" => "Large v3",
        "large-v3-turbo" => "Large v3 Turbo",
        _ => return None,
    };
    let english = if english { " English" } else { "" };
    let compact = if compact { " (compact)" } else { "" };
    Some(format!("Whisper {size}{english}{compact}"))
}

/// `None` when the file is not a complete, plausible whisper model.
pub fn inspect(path: &Path) -> io::Result<Option<Whisper>> {
    let file = File::open(path)?;
    let length = file.metadata()?.len();
    match walk(&mut BufReader::new(file), length) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
        other => other,
    }
}

fn walk(input: &mut (impl Read + Seek), length: u64) -> io::Result<Option<Whisper>> {
    if u32::from_le_bytes(bytes(input)?) != MAGIC {
        return Ok(None);
    }
    let mut p = [0i32; 11];
    for value in &mut p {
        *value = int(input)?;
    }
    let [vocabulary, audio_ctx, audio_state, audio_head, audio_layer, text_ctx, text_state, text_head, text_layer, mels, kind] =
        p;
    let plausible = (50_000..=60_000).contains(&vocabulary)
        && audio_ctx == 1500
        && text_ctx == 448
        && [audio_state, text_state]
            .iter()
            .all(|n| (128..=4096).contains(n))
        && [audio_head, audio_layer, text_head, text_layer]
            .iter()
            .all(|n| (1..=64).contains(n))
        && [80, 128].contains(&mels)
        && (0..=30_000).contains(&kind);
    if !plausible {
        return Ok(None);
    }

    let (filter_mels, filter_bins) = (int(input)?, int(input)?);
    if filter_mels != mels || filter_bins != 201 {
        return Ok(None);
    }
    skip(input, i64::from(filter_mels) * i64::from(filter_bins) * 4)?;

    let words = int(input)?;
    if !(1..=vocabulary).contains(&words) {
        return Ok(None);
    }
    for _ in 0..words {
        let size = int(input)?;
        if !(0..=1024).contains(&size) {
            return Ok(None);
        }
        skip(input, size.into())?;
    }

    let mut tensors = 0;
    loop {
        let position = input.stream_position()?;
        if position >= length {
            let complete = position == length && tensors >= 10 * (audio_layer + text_layer);
            return Ok(complete.then_some(Whisper {
                multilingual: vocabulary >= MULTILINGUAL_VOCABULARY,
            }));
        }
        let (dimensions, name, kind) = (int(input)?, int(input)?, int(input)?);
        if !(1..=4).contains(&dimensions) || !(1..=256).contains(&name) {
            return Ok(None);
        }
        let Some((block, block_bytes)) = block_size(kind) else {
            return Ok(None);
        };
        let mut elements = 1i64;
        for _ in 0..dimensions {
            let size = int(input)?;
            if !(1..=100_000).contains(&size) {
                return Ok(None);
            }
            elements = match elements.checked_mul(size.into()) {
                Some(n) if n < 1 << 32 => n,
                _ => return Ok(None),
            };
        }
        if elements % block != 0 {
            return Ok(None);
        }
        skip(input, i64::from(name) + elements / block * block_bytes)?;
        tensors += 1;
    }
}

/// Elements and bytes per block, for the tensor types whisper.cpp writes.
fn block_size(kind: i32) -> Option<(i64, i64)> {
    Some(match kind {
        0 => (1, 4),
        1 | 30 => (1, 2),
        2 => (32, 18),
        3 => (32, 20),
        6 => (32, 22),
        7 => (32, 24),
        8 => (32, 34),
        10 => (256, 84),
        11 => (256, 110),
        12 => (256, 144),
        13 => (256, 176),
        14 => (256, 210),
        _ => return None,
    })
}

fn bytes(input: &mut impl Read) -> io::Result<[u8; 4]> {
    let mut buffer = [0; 4];
    input.read_exact(&mut buffer)?;
    Ok(buffer)
}

fn int(input: &mut impl Read) -> io::Result<i32> {
    bytes(input).map(i32::from_le_bytes)
}

fn skip(input: &mut impl Seek, count: i64) -> io::Result<()> {
    input.seek(SeekFrom::Current(count)).map(|_| ())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// The smallest file that passes: one layer on each side, tiny tensors.
    pub fn sample() -> Vec<u8> {
        let mut out = Vec::new();
        let mut put = |values: &[i32]| values.iter().for_each(|v| out.extend(v.to_le_bytes()));
        put(&[MAGIC as i32, 51_866, 1500, 128, 2, 1, 448, 128, 2, 1, 80, 1]);
        put(&[80, 201]);
        put(&vec![0; 80 * 201]);
        put(&[2, 4, 0, 0]);
        for _ in 0..20 {
            // One f32 tensor of two elements with a four-byte name.
            put(&[1, 4, 0, 2, 0, 0, 0]);
        }
        out
    }

    fn check(data: &[u8]) -> Option<Whisper> {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), data).unwrap();
        inspect(file.path()).unwrap()
    }

    #[test]
    fn names_published_files_readably() {
        let names = [
            ("ggml-base-q5_1", Some("Whisper Base (compact)")),
            ("ggml-small.en", Some("Whisper Small English")),
            ("ggml-large-v3-turbo", Some("Whisper Large v3 Turbo")),
            ("ggml-mine", None),
            ("base", None),
        ];
        for (stem, name) in names {
            assert_eq!(title(stem).as_deref(), name, "{stem}");
        }
    }

    #[test]
    fn accepts_only_complete_files() {
        let good = sample();
        assert_eq!(check(&good), Some(Whisper { multilingual: true }));
        assert_eq!(check(&good[..good.len() - 1]), None, "truncated");
        assert_eq!(check(&[&good[..], b"x"].concat()), None, "trailing data");
        assert_eq!(check(b"#!/bin/sh\nrm -rf /\n"), None);
        assert_eq!(check(b""), None);
        let mut wrong = good;
        wrong[8..12].copy_from_slice(&i32::MAX.to_le_bytes());
        assert_eq!(check(&wrong), None, "absurd sizes");
    }
}
