//! Persistent version history for transcripts. Independent from single-step
//! undo (`transcript_revisions`), and preserved across application restarts.

use crate::db::{json, to_json};
use crate::error::{invalid, not_found, R};
use crate::meetings;
use crate::search::fold;
use crate::store::now_ms;
use crate::transcript::load_segments;
use crate::Store;
use md_types::{Result, Segment, Speaker, TranscriptVersion, TranscriptVersionInfo};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Non-original snapshots kept per meeting. The original is always kept.
const MAX_VERSIONS: u32 = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredSpeaker {
    pub id: String,
    pub name: String,
    pub renamed: bool,
    pub color: u32,
    pub merged_into: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Snapshot {
    pub speakers: Vec<StoredSpeaker>,
    pub segments: Vec<Segment>,
}

pub(crate) fn load_all_speakers(db: &Connection, meeting_id: &str) -> R<Vec<StoredSpeaker>> {
    let mut statement = db.prepare_cached(
        "SELECT id, name, renamed, color, merged_into
         FROM speakers WHERE meeting_id = ?1 ORDER BY color",
    )?;
    let rows = statement.query_map([meeting_id], |r| {
        Ok(StoredSpeaker {
            id: r.get(0)?,
            name: r.get(1)?,
            renamed: r.get(2)?,
            color: r.get(3)?,
            merged_into: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn capture_snapshot(db: &Connection, meeting_id: &str) -> R<Snapshot> {
    Ok(Snapshot {
        speakers: load_all_speakers(db, meeting_id)?,
        segments: load_segments(db, meeting_id)?,
    })
}

pub(crate) fn apply_snapshot(db: &Connection, meeting_id: &str, snapshot: &Snapshot) -> R<()> {
    db.execute(
        "DELETE FROM transcript_segments WHERE meeting_id = ?1",
        [meeting_id],
    )?;
    db.execute("DELETE FROM speakers WHERE meeting_id = ?1", [meeting_id])?;
    let mut insert_speaker = db.prepare_cached(
        "INSERT INTO speakers (id, meeting_id, name, renamed, color, merged_into)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for s in &snapshot.speakers {
        insert_speaker.execute(params![
            s.id,
            meeting_id,
            s.name,
            s.renamed,
            s.color,
            s.merged_into
        ])?;
    }
    let mut insert_segment = db.prepare_cached(
        "INSERT INTO transcript_segments (
             id, meeting_id, position, track_index, start_ms, end_ms,
             speaker_id, original_speaker_id, text, text_search, edited, language, review
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
    )?;
    for (position, seg) in snapshot.segments.iter().enumerate() {
        insert_segment.execute(params![
            seg.id,
            meeting_id,
            position,
            seg.track_index,
            seg.start_ms,
            seg.end_ms,
            seg.speaker_id,
            seg.original_speaker_id,
            seg.text,
            fold(&seg.text),
            seg.edited,
            seg.language,
            to_json(&seg.review)?
        ])?;
    }
    Ok(())
}

fn insert_snapshot(
    db: &Connection,
    meeting_id: &str,
    at_ms: i64,
    label: &str,
    is_original: bool,
    snapshot: &Snapshot,
) -> R<()> {
    db.execute(
        "INSERT INTO transcript_versions (meeting_id, at_ms, label, is_original, snapshot)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![meeting_id, at_ms, label, is_original, to_json(snapshot)?],
    )?;
    if !is_original {
        db.execute(
            "DELETE FROM transcript_versions
             WHERE meeting_id = ?1 AND is_original = 0 AND id <= (
                 SELECT id FROM transcript_versions
                 WHERE meeting_id = ?1 AND is_original = 0
                 ORDER BY id DESC LIMIT 1 OFFSET ?2
             )",
            params![meeting_id, MAX_VERSIONS],
        )?;
    }
    Ok(())
}

/// Saves the brand-new original transcript snapshot after transcription.
pub(crate) fn record_original(db: &Connection, meeting_id: &str, at_ms: i64) -> R<()> {
    let snapshot = capture_snapshot(db, meeting_id)?;
    insert_snapshot(
        db,
        meeting_id,
        at_ms,
        "Original transcript",
        true,
        &snapshot,
    )
}

/// For meetings created before version history existed, capture their state
/// before the first edit so the original transcript is never lost.
pub(crate) fn ensure_original(db: &Connection, meeting_id: &str) -> R<()> {
    let has_any: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM transcript_versions WHERE meeting_id = ?1)",
        [meeting_id],
        |r| r.get(0),
    )?;
    if has_any {
        return Ok(());
    }
    let has_segments: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM transcript_segments WHERE meeting_id = ?1)",
        [meeting_id],
        |r| r.get(0),
    )?;
    if !has_segments {
        return Ok(());
    }
    let created_at_ms: i64 = db.query_row(
        "SELECT created_at_ms FROM meetings WHERE id = ?1",
        [meeting_id],
        |r| r.get(0),
    )?;
    record_original(db, meeting_id, created_at_ms)
}

/// Appends a new version snapshot after an edit or restore.
pub(crate) fn record_version(db: &Connection, meeting_id: &str, label: &str) -> R<()> {
    let snapshot = capture_snapshot(db, meeting_id)?;
    insert_snapshot(db, meeting_id, now_ms(), label, false, &snapshot)
}

fn public_speakers(snapshot: &Snapshot) -> Vec<Speaker> {
    let mut counts: HashMap<&str, (u32, i64)> = HashMap::new();
    for seg in &snapshot.segments {
        if let Some(ref sid) = seg.speaker_id {
            let entry = counts.entry(sid.as_str()).or_insert((0, 0));
            entry.0 += 1;
            entry.1 += (seg.end_ms - seg.start_ms).max(0);
        }
    }
    snapshot
        .speakers
        .iter()
        .filter(|s| s.merged_into.is_none())
        .map(|s| {
            let (segment_count, speech_ms) = counts.get(s.id.as_str()).copied().unwrap_or((0, 0));
            Speaker {
                id: s.id.clone(),
                name: s.name.clone(),
                renamed: s.renamed,
                color: s.color,
                segment_count,
                speech_ms,
            }
        })
        .collect()
}

impl Store {
    /// Lists saved versions for a meeting, newest first.
    pub fn list_transcript_versions(&self, meeting_id: &str) -> Result<Vec<TranscriptVersionInfo>> {
        self.0.read(|db| {
            meetings::load(db, meeting_id)?;
            let mut statement = db.prepare_cached(
                "SELECT id, at_ms, label, is_original, snapshot
                 FROM transcript_versions WHERE meeting_id = ?1
                 ORDER BY id DESC",
            )?;
            let rows = statement.query_map([meeting_id], |r| {
                let id: i64 = r.get(0)?;
                let snapshot: Snapshot = json(r, 4)?;
                let speaker_count = snapshot
                    .speakers
                    .iter()
                    .filter(|s| s.merged_into.is_none())
                    .count() as u32;
                Ok(TranscriptVersionInfo {
                    id: id.to_string(),
                    at_ms: r.get(1)?,
                    label: r.get(2)?,
                    is_original: r.get(3)?,
                    speaker_count,
                    segment_count: snapshot.segments.len() as u32,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    /// Loads one version snapshot for previewing or diffing.
    pub fn transcript_version(
        &self,
        meeting_id: &str,
        version_id: &str,
    ) -> Result<TranscriptVersion> {
        let numeric_id: i64 = version_id
            .parse()
            .map_err(|_| invalid("That version could not be found."))?;
        self.0.read(|db| {
            meetings::load(db, meeting_id)?;
            let row = db
                .query_row(
                    "SELECT id, at_ms, label, is_original, snapshot
                     FROM transcript_versions WHERE meeting_id = ?1 AND id = ?2",
                    params![meeting_id, numeric_id],
                    |r| {
                        let id: i64 = r.get(0)?;
                        let snapshot: Snapshot = json(r, 4)?;
                        Ok(TranscriptVersion {
                            id: id.to_string(),
                            at_ms: r.get(1)?,
                            label: r.get(2)?,
                            is_original: r.get(3)?,
                            speakers: public_speakers(&snapshot),
                            segments: snapshot.segments,
                        })
                    },
                )
                .optional()?;
            row.ok_or_else(|| not_found().into())
        })
    }

    /// Restores a previous version as the live transcript, records the restore
    /// in version history, and saves the prior state so Undo can reverse it.
    pub fn restore_transcript_version(&self, meeting_id: &str, version_id: &str) -> Result<()> {
        let numeric_id: i64 = version_id
            .parse()
            .map_err(|_| invalid("That version could not be found."))?;
        self.0.write(|tx| {
            meetings::load(tx, meeting_id)?;
            let row = tx
                .query_row(
                    "SELECT label, is_original, snapshot
                     FROM transcript_versions WHERE meeting_id = ?1 AND id = ?2",
                    params![meeting_id, numeric_id],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, bool>(1)?,
                            json::<Snapshot>(r, 2)?,
                        ))
                    },
                )
                .optional()?;
            let Some((_label, is_original, target)) = row else {
                return Err(not_found().into());
            };
            let current = capture_snapshot(tx, meeting_id)?;
            crate::edits::remember_restore(tx, meeting_id, current)?;
            apply_snapshot(tx, meeting_id, &target)?;
            let restored_label = if is_original {
                "Restored original"
            } else {
                "Restored version"
            };
            record_version(tx, meeting_id, restored_label)?;
            Ok(())
        })
    }
}
