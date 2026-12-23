//! The on-disk audio block: a 60-byte header, ciphertext, 16-byte tag.
//! Integers are little-endian. The whole header is authenticated.
//!
//! | offset | size | field |
//! |---|---|---|
//! | 0 | 4 | magic `MDAB` |
//! | 4 | 2 | version |
//! | 6 | 1 | flags, bit 0: audio is missing before this block |
//! | 7 | 1 | reserved, 0 |
//! | 8 | 16 | meeting id |
//! | 24 | 4 | track index |
//! | 28 | 8 | sequence number |
//! | 36 | 8 | start, µs |
//! | 44 | 8 | end, µs |
//! | 52 | 4 | sample count |
//! | 56 | 4 | sample rate |

use crate::crypto::{Key, NONCE_LEN, TAG_LEN};
use crate::error::corrupted;
use md_types::{Result, SAMPLE_RATE};
use uuid::Uuid;
use zeroize::Zeroizing;

const MAGIC: &[u8; 4] = b"MDAB";
const VERSION: u16 = 1;
const HEADER_LEN: usize = 60;
/// Five minutes: the most audio one block, and so one buffer, may hold.
pub(crate) const MAX_SAMPLES: usize = 5 * 60 * SAMPLE_RATE as usize;
pub(crate) const MAX_FILE_LEN: u64 = file_len(MAX_SAMPLES) as u64;

/// Which block this is. It decides the nonce, so it must never repeat for a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Position {
    pub meeting: Uuid,
    pub track: u32,
    pub seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Header {
    pub at: Position,
    pub start_us: i64,
    pub end_us: i64,
    pub samples: u32,
    pub gap_before: bool,
}

pub(crate) const fn file_len(samples: usize) -> usize {
    HEADER_LEN + samples * 2 + TAG_LEN
}

pub(crate) fn file_name(track: u32, seq: u64) -> String {
    format!("t{track:03}-{seq:010}.mdab")
}

pub(crate) fn parse_file_name(name: &str) -> Option<(u32, u64)> {
    let (track, seq) = name
        .strip_prefix('t')?
        .strip_suffix(".mdab")?
        .split_once('-')?;
    let parsed = (track.parse().ok()?, seq.parse().ok()?);
    (file_name(parsed.0, parsed.1) == name).then_some(parsed)
}

fn nonce(at: Position) -> [u8; NONCE_LEN] {
    let mut nonce = [0; NONCE_LEN];
    nonce[..4].copy_from_slice(&at.track.to_be_bytes());
    nonce[4..].copy_from_slice(&at.seq.to_be_bytes());
    nonce
}

impl Header {
    fn encode(&self) -> [u8; HEADER_LEN] {
        let mut out = [0; HEADER_LEN];
        let mut at = 0;
        let mut put = |bytes: &[u8]| {
            out[at..at + bytes.len()].copy_from_slice(bytes);
            at += bytes.len();
        };
        put(MAGIC);
        put(&VERSION.to_le_bytes());
        put(&[u8::from(self.gap_before), 0]);
        put(self.at.meeting.as_bytes());
        put(&self.at.track.to_le_bytes());
        put(&self.at.seq.to_le_bytes());
        put(&self.start_us.to_le_bytes());
        put(&self.end_us.to_le_bytes());
        put(&self.samples.to_le_bytes());
        put(&SAMPLE_RATE.to_le_bytes());
        out
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        fn take<const N: usize>(bytes: &[u8], at: usize) -> Option<[u8; N]> {
            bytes.get(at..at + N)?.try_into().ok()
        }
        let known = take::<4>(bytes, 0)? == *MAGIC
            && u16::from_le_bytes(take(bytes, 4)?) == VERSION
            && bytes[6] <= 1
            && bytes[7] == 0
            && u32::from_le_bytes(take(bytes, 56)?) == SAMPLE_RATE;
        known.then_some(Self {
            at: Position {
                meeting: Uuid::from_bytes(take(bytes, 8)?),
                track: u32::from_le_bytes(take(bytes, 24)?),
                seq: u64::from_le_bytes(take(bytes, 28)?),
            },
            start_us: i64::from_le_bytes(take(bytes, 36)?),
            end_us: i64::from_le_bytes(take(bytes, 44)?),
            samples: u32::from_le_bytes(take(bytes, 52)?),
            gap_before: bytes[6] == 1,
        })
    }
}

/// Encrypts samples into a complete file image. The buffer is sized once so
/// no reallocation can leave plaintext behind.
pub(crate) fn seal(key: &Key, header: &Header, samples: &[i16]) -> Result<Zeroizing<Vec<u8>>> {
    let encoded = header.encode();
    let mut file = Zeroizing::new(Vec::with_capacity(file_len(samples.len())));
    file.extend_from_slice(&encoded);
    for sample in samples {
        file.extend_from_slice(&sample.to_le_bytes());
    }
    let tag = key.encrypt(&nonce(header.at), &encoded, &mut file[HEADER_LEN..])?;
    file.extend_from_slice(&tag);
    Ok(file)
}

/// Decrypts a file image that must be the block at `at`.
pub(crate) fn open(
    key: &Key,
    at: Position,
    mut file: Zeroizing<Vec<u8>>,
) -> Result<(Header, Zeroizing<Vec<i16>>)> {
    let header =
        Header::decode(&file).ok_or_else(|| corrupted("An audio block is not readable."))?;
    if header.at != at {
        return Err(corrupted("An audio block is out of place."));
    }
    if header.samples as usize > MAX_SAMPLES || file.len() != file_len(header.samples as usize) {
        return Err(corrupted("An audio block is incomplete."));
    }
    let (head, rest) = file.split_at_mut(HEADER_LEN);
    let (body, tag) = rest.split_at_mut(header.samples as usize * 2);
    if !key.decrypt(&nonce(at), head, body, tag) {
        return Err(corrupted("An audio block failed its integrity check."));
    }
    let mut samples = Zeroizing::new(Vec::with_capacity(body.len() / 2));
    samples.extend(body.as_chunks().0.iter().map(|b| i16::from_le_bytes(*b)));
    Ok((header, samples))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn sample() -> (Key, Header, Vec<i16>) {
        let samples: Vec<i16> = (0..400).map(|i| i * 7 - 900).collect();
        let at = Position {
            meeting: Uuid::new_v4(),
            track: 2,
            seq: 9,
        };
        let header = Header {
            at,
            start_us: 5,
            end_us: 25_005,
            samples: 400,
            gap_before: true,
        };
        (Key::generate().unwrap(), header, samples)
    }

    #[test]
    fn round_trip() {
        let (key, header, samples) = sample();
        let file = seal(&key, &header, &samples).unwrap();
        assert_eq!(file.len(), file_len(400));
        let (read, pcm) = open(&key, header.at, file).unwrap();
        assert_eq!(read, header);
        assert_eq!(*pcm, samples);
    }

    #[test]
    fn every_changed_byte_is_detected() {
        let (key, header, samples) = sample();
        let file = seal(&key, &header, &samples).unwrap();
        for i in 0..file.len() {
            for bit in [1, 0x80] {
                let mut bad = file.clone();
                bad[i] ^= bit;
                assert!(open(&key, header.at, bad).is_err(), "byte {i}");
            }
        }
    }

    /// The structural checks run first, so this proves that the tag itself
    /// covers the fields they do not compare.
    #[test]
    fn header_is_authenticated() {
        let (key, header, samples) = sample();
        let file = seal(&key, &header, &samples).unwrap();
        for changed in [
            Header {
                start_us: 6,
                ..header.clone()
            },
            Header {
                end_us: 6,
                ..header.clone()
            },
            Header {
                gap_before: false,
                ..header.clone()
            },
            Header {
                at: Position {
                    seq: 10,
                    ..header.at
                },
                ..header.clone()
            },
            Header {
                at: Position {
                    track: 3,
                    ..header.at
                },
                ..header.clone()
            },
            Header {
                at: Position {
                    meeting: Uuid::new_v4(),
                    ..header.at
                },
                ..header.clone()
            },
        ] {
            let mut bad = file.clone();
            bad[..HEADER_LEN].copy_from_slice(&changed.encode());
            assert!(open(&key, changed.at, bad).is_err());
        }
    }

    #[test]
    fn truncated_or_extended_files_are_rejected() {
        let (key, header, samples) = sample();
        let file = seal(&key, &header, &samples).unwrap();
        for len in [0, 3, HEADER_LEN, file.len() - 1] {
            assert!(open(&key, header.at, Zeroizing::new(file[..len].to_vec())).is_err());
        }
        let mut longer = file.clone();
        longer.push(0);
        assert!(open(&key, header.at, longer).is_err());
    }

    #[test]
    fn nonces_differ_for_every_position() {
        let meeting = Uuid::new_v4();
        let mut seen = HashSet::new();
        for track in [0, 1, 2, 255, 256, u32::MAX] {
            for seq in (0..2000).chain([u64::from(u32::MAX), u64::MAX]) {
                assert!(seen.insert(nonce(Position {
                    meeting,
                    track,
                    seq
                })));
            }
        }
    }

    #[test]
    fn file_names_parse_strictly() {
        assert_eq!(parse_file_name(&file_name(3, 12)), Some((3, 12)));
        for bad in [
            "t3-12.mdab",
            ".t003-0000000012.mdab.part",
            "t003-+000000012.mdab",
            "x",
        ] {
            assert_eq!(parse_file_name(bad), None);
        }
    }
}
