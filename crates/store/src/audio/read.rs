use super::{meeting_uuid, record};
use crate::block::{self, Header, Position, MAX_FILE_LEN};
use crate::crypto::Key;
use crate::error::{self, corrupted, storage_unavailable};
use crate::Store;
use md_types::Result;
use rusqlite::OptionalExtension;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;
use zeroize::Zeroizing;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockInfo {
    pub seq: u64,
    pub start_us: i64,
    pub end_us: i64,
    pub samples: u32,
    /// Audio is missing before this block, either because it was never
    /// captured or because recovery found the previous block damaged.
    pub gap_before: bool,
}

impl Store {
    /// A track's readable blocks in order. Fails if any block recorded by
    /// `finish_audio` has no row. A track whose audio went with an earlier key
    /// has none.
    pub fn blocks(&self, meeting_id: &str, track_index: u32) -> Result<Vec<BlockInfo>> {
        self.audio_key(meeting_id)?;
        self.0.read(|db| {
            let Some(expected) = Self::require_track(db, meeting_id, track_index)? else {
                return Ok(vec![]);
            };
            let mut statement = db.prepare_cached(
                "SELECT seq, start_us, end_us, samples, gap_before, damaged FROM audio_chunks
                 WHERE meeting_id = ?1 AND track_index = ?2 ORDER BY seq",
            )?;
            let mut rows = statement.query((meeting_id, track_index))?;
            let (mut blocks, mut count, mut lost) = (vec![], 0, false);
            while let Some(r) = rows.next()? {
                let seq: u64 = r.get(0)?;
                if seq != count {
                    return Err(corrupted("Part of this meeting's audio is missing.").into());
                }
                count += 1;
                if r.get(5)? {
                    lost = true;
                    continue;
                }
                blocks.push(BlockInfo {
                    seq,
                    start_us: r.get(1)?,
                    end_us: r.get(2)?,
                    samples: r.get(3)?,
                    gap_before: r.get::<_, bool>(4)? || lost,
                });
                lost = false;
            }
            if expected.is_some_and(|n| n != count) {
                return Err(corrupted("The end of this meeting's audio is missing.").into());
            }
            Ok(blocks)
        })
    }

    /// Decrypts one block after checking that it is the right one, complete
    /// and unchanged.
    pub fn read_block(
        &self,
        meeting_id: &str,
        track_index: u32,
        seq: u64,
    ) -> Result<Zeroizing<Vec<i16>>> {
        let at = Position {
            meeting: meeting_uuid(meeting_id)?,
            track: track_index,
            seq,
        };
        let (record, row) = self.0.read(|db| {
            let row = db
                .prepare_cached(
                    "SELECT start_us, end_us, samples, gap_before FROM audio_chunks
                     WHERE meeting_id = ?1 AND track_index = ?2 AND seq = ?3 AND damaged = 0",
                )?
                .query_row((meeting_id, track_index, seq), |r| {
                    Ok(Header {
                        at,
                        start_us: r.get(0)?,
                        end_us: r.get(1)?,
                        samples: r.get(2)?,
                        gap_before: r.get(3)?,
                    })
                })
                .optional()?;
            Ok((record(db, meeting_id)?, row))
        })?;
        let key = self.key_of(&record, meeting_id)?;
        let row = row.ok_or_else(|| corrupted("An audio block is missing."))?;
        let root = self.audio_root(record.root.as_deref());
        let (header, samples) = load(&key, &root, at)?;
        if header != row {
            return Err(corrupted("An audio block does not match its record."));
        }
        Ok(samples)
    }
}

/// Reads and authenticates one block file.
pub(super) fn load(key: &Key, root: &Path, at: Position) -> Result<(Header, Zeroizing<Vec<i16>>)> {
    let path = root
        .join(at.meeting.to_string())
        .join(block::file_name(at.track, at.seq));
    let mut file = File::open(path).map_err(|e| match e.kind() {
        // A missing root is an unplugged drive, not lost audio.
        ErrorKind::NotFound if root.is_dir() => corrupted("An audio block is missing."),
        ErrorKind::NotFound => storage_unavailable(),
        _ => error::io(&e),
    })?;
    let len = file.metadata().map_err(|e| error::io(&e))?.len();
    if len > MAX_FILE_LEN {
        return Err(corrupted("An audio block is not readable."));
    }
    let mut bytes = Zeroizing::new(vec![0; len as usize]);
    file.read_exact(&mut bytes).map_err(|e| match e.kind() {
        ErrorKind::UnexpectedEof => corrupted("An audio block is incomplete."),
        _ => error::io(&e),
    })?;
    block::open(key, at, bytes)
}
