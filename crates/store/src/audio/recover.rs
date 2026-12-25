use super::{meeting_uuid, read, record};
use crate::block::{self, Header, Position};
use crate::error::{self, state, storage_unavailable, R};
use crate::meetings::load_tracks;
use crate::store::lock;
use crate::Store;
use md_types::{AudioState, ErrorCode, Result};
use rusqlite::Connection;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredAudio {
    pub duration_ms: i64,
    /// Blocks that were read and authenticated, all tracks.
    pub blocks: u32,
    /// Plain-language findings; empty when nothing was lost.
    pub problems: Vec<String>,
}

pub(super) fn insert_row(db: &Connection, meeting_id: &str, header: &Header) -> R<()> {
    db.prepare_cached(
        "INSERT INTO audio_chunks (meeting_id, track_index, seq, start_us, end_us, samples, gap_before, bytes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?
    .execute(rusqlite::params![
        meeting_id,
        header.at.track,
        header.at.seq,
        header.start_us,
        header.end_us,
        header.samples,
        header.gap_before,
        block::file_len(header.samples as usize)
    ])?;
    Ok(())
}

/// Files of one meeting, by what their names claim.
#[derive(Default)]
struct Found {
    blocks: BTreeMap<u32, BTreeSet<u64>>,
    unfinished: Vec<std::path::PathBuf>,
}

fn scan(dir: &Path) -> std::io::Result<Found> {
    let mut found = Found::default();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if let Some((track, seq)) = block::parse_file_name(name) {
            found.blocks.entry(track).or_default().insert(seq);
        } else if name.starts_with(".t") && name.ends_with(".part") {
            found.unfinished.push(entry.path());
        }
    }
    Ok(found)
}

/// The verdict on one track.
#[derive(Default)]
struct Check {
    good: Vec<Header>,
    /// Numbers that should be readable and are not.
    bad: BTreeSet<u64>,
}

impl Store {
    /// Repairs a meeting after a crash and finishes its audio. Every block is
    /// authenticated: files the database missed are adopted, and unreadable
    /// or missing ones are left out of `blocks`, marked as a gap.
    ///
    /// Of a meeting that was recorded further, only the part recorded last is
    /// looked at. The parts before it were finished, and what `finish_audio`
    /// wrote down about them stays, so that a loss there is still noticed.
    pub fn recover_audio(&self, meeting_id: &str) -> Result<RecoveredAudio> {
        if lock(&self.0.writers).any(meeting_id) {
            return Err(state("This meeting is still recording."));
        }
        let (record, tracks, last) = self.0.read(|db| {
            let last = super::part::last_part(db, meeting_id)?;
            let mut tracks = load_tracks(db, meeting_id)?;
            tracks.retain(|t| last.contains(&t.index));
            Ok((record(db, meeting_id)?, tracks, last))
        })?;
        let key = self.key_of(&record, meeting_id)?;
        let root = self.audio_root(record.root.as_deref());
        if !root.is_dir() {
            return Err(storage_unavailable());
        }
        let mut problems = vec![];
        let found = match scan(&root.join(meeting_id)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                problems.push("The folder with this meeting's audio is missing.".to_owned());
                Found::default()
            }
            other => other.map_err(|e| error::io(&e))?,
        };

        let meeting = meeting_uuid(meeting_id)?;
        let mut checks = vec![];
        for track in &tracks {
            let rows = self.rows(meeting_id, track.index)?;
            let empty = BTreeSet::new();
            let files = found.blocks.get(&track.index).unwrap_or(&empty);
            let mut check = Check::default();
            for &seq in rows.union(files) {
                match read::load(
                    &key,
                    &root,
                    Position {
                        meeting,
                        track: track.index,
                        seq,
                    },
                ) {
                    Ok((header, _)) => check.good.push(header),
                    Err(e) if e.code == ErrorCode::AudioCorrupted => {
                        check.bad.insert(seq);
                    }
                    Err(e) => return Err(e),
                }
            }
            // Only rows and authentic files prove that lower numbers existed;
            // anyone can invent a file name.
            let good: BTreeSet<u64> = check.good.iter().map(|h| h.at.seq).collect();
            let proven = good.union(&rows).max().copied();
            if let Some(last) = proven {
                check
                    .bad
                    .extend((0..=last).filter(|seq| !good.contains(seq)));
            }
            match check.bad.len() {
                0 => {}
                1 => problems.push(format!(
                    "Track {}: 1 block is missing or damaged.",
                    track.index + 1
                )),
                n => problems.push(format!(
                    "Track {}: {n} blocks are missing or damaged.",
                    track.index + 1
                )),
            }
            check
                .bad
                .retain(|&seq| proven.is_some_and(|last| seq <= last));
            checks.push((track.index, rows, check));
        }
        if !found.unfinished.is_empty() {
            problems.push("The last moment before the interruption was not saved.".into());
        }

        let blocks = checks.iter().map(|(_, _, c)| c.good.len() as u32).sum();
        let duration_ms = self.0.write(|tx| {
            // The audio may have been disposed of while files were read.
            if super::record(tx, meeting_id)?.state != AudioState::Available {
                return Err(error::disposed().into());
            }
            for (track, rows, check) in &checks {
                apply(tx, meeting_id, *track, rows, check)?;
            }
            // An earlier part may end later than anything saved of this one,
            // and its audio may be gone.
            let duration_ms: i64 = tx.query_row(
                "SELECT max(coalesce((SELECT max(end_us) FROM audio_chunks
                                      WHERE meeting_id = ?1), 0) / 1000,
                            (SELECT coalesce(duration_before_ms, 0) FROM meetings
                             LEFT JOIN unwritten_parts ON meeting_id = id WHERE id = ?1))",
                [meeting_id],
                |r| r.get(0),
            )?;
            tx.execute(
                "UPDATE meetings SET duration_ms = ?2 WHERE id = ?1",
                (meeting_id, duration_ms),
            )?;
            for track in &last {
                tx.execute(
                    "UPDATE meeting_tracks SET expected_blocks = NULL
                     WHERE meeting_id = ?1 AND track_index = ?2",
                    (meeting_id, track),
                )?;
            }
            let detail = format!("blocks={blocks} problems={}", problems.len());
            crate::maintenance::record(tx, "audio_recovered", Some(meeting_id), &detail)?;
            Ok(duration_ms)
        })?;
        self.finish_audio(meeting_id)?;
        for path in found.unfinished {
            let _ = std::fs::remove_file(path);
        }
        Ok(RecoveredAudio {
            duration_ms,
            blocks,
            problems,
        })
    }

    fn rows(&self, meeting_id: &str, track_index: u32) -> Result<BTreeSet<u64>> {
        self.0.read(|db| {
            let mut statement = db.prepare_cached(
                "SELECT seq FROM audio_chunks WHERE meeting_id = ?1 AND track_index = ?2",
            )?;
            let rows = statement.query_map((meeting_id, track_index), |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }
}

fn apply(
    db: &Connection,
    meeting_id: &str,
    track: u32,
    rows: &BTreeSet<u64>,
    check: &Check,
) -> R<()> {
    for header in &check.good {
        if rows.contains(&header.at.seq) {
            db.prepare_cached(
                "UPDATE audio_chunks SET damaged = 0
                 WHERE meeting_id = ?1 AND track_index = ?2 AND seq = ?3 AND damaged = 1",
            )?
            .execute((meeting_id, track, header.at.seq))?;
        } else {
            insert_row(db, meeting_id, header)?;
        }
    }
    for seq in &check.bad {
        // A block known only by its number gets an empty row to keep its place.
        db.prepare_cached(
            "INSERT INTO audio_chunks
                 (meeting_id, track_index, seq, start_us, end_us, samples, gap_before, bytes, damaged)
             VALUES (?1, ?2, ?3, 0, 0, 0, 0, 0, 1)
             ON CONFLICT DO UPDATE SET damaged = 1",
        )?
        .execute((meeting_id, track, seq))?;
    }
    Ok(())
}
