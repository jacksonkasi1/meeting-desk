//! Persistent version history for transcripts. Independent from single-step
//! undo (`transcript_revisions`), and preserved across application restarts.

use crate::db::{json, to_json};
use crate::error::{invalid, not_found, R};
use crate::meetings;
use crate::search::fold;
use crate::store::now_ms;
use crate::transcript::load_segments;
use crate::Store;
use md_types::{
    Result, Segment, Speaker, TranscriptVersion, TranscriptVersionInfo, UsedModel, UsedModels,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Non-original snapshots kept per meeting. The original is always kept.
const MAX_VERSIONS: u32 = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Ids of the models that made it; no speech model when that is not known.
    #[serde(default)]
    pub speech_model: Option<String>,
    #[serde(default)]
    pub speaker_model: Option<String>,
    /// How many parts of the meeting it holds. One when it is not said: it is
    /// from before a meeting could be recorded further.
    #[serde(default)]
    pub parts: Option<u32>,
}

impl Snapshot {
    /// Whether a person reads the same in both. Flags are not part of it.
    fn reads_like(&self, other: &Self) -> bool {
        let words = |s: &Self| -> Vec<_> {
            let words = |g: &Segment| (g.id.clone(), g.speaker_id.clone(), g.text.clone());
            s.segments.iter().map(words).collect()
        };
        self.speakers == other.speakers && words(self) == words(other)
    }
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
    let meeting = meetings::load(db, meeting_id)?;
    Ok(Snapshot {
        speakers: load_all_speakers(db, meeting_id)?,
        segments: load_segments(db, meeting_id)?,
        speech_model: meeting.speech_model,
        speaker_model: meeting.speaker_model,
        parts: Some(crate::audio::written_parts(db, meeting_id)?),
    })
}

/// Puts a saved transcript back. What was recorded after it was saved is not
/// in it and stays: the passages of later parts, and whoever speaks in them.
pub(crate) fn apply_snapshot(db: &Connection, meeting_id: &str, snapshot: &Snapshot) -> R<()> {
    let held = snapshot.parts.unwrap_or(1);
    db.execute(
        "DELETE FROM transcript_segments WHERE meeting_id = ?1 AND track_index NOT IN
             (SELECT track_index FROM meeting_tracks WHERE meeting_id = ?1 AND part >= ?2)",
        (meeting_id, held),
    )?;
    db.execute(
        "DELETE FROM speakers WHERE meeting_id = ?1 AND id NOT IN
             (SELECT speaker_id FROM transcript_segments
              WHERE meeting_id = ?1 AND speaker_id IS NOT NULL
              UNION SELECT original_speaker_id FROM transcript_segments
              WHERE meeting_id = ?1 AND original_speaker_id IS NOT NULL)",
        [meeting_id],
    )?;
    // Those of later parts alone come after the others.
    let ids: Vec<&str> = snapshot.speakers.iter().map(|s| s.id.as_str()).collect();
    let next = snapshot.speakers.iter().map(|s| s.color + 1).max();
    let later: Vec<String> = db
        .prepare(
            "SELECT id FROM speakers WHERE meeting_id = ?1
             AND id NOT IN (SELECT value FROM json_each(?2)) ORDER BY color, id",
        )?
        .query_map((meeting_id, to_json(&ids)?), |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for (color, id) in (next.unwrap_or(0)..).zip(&later) {
        db.execute("UPDATE speakers SET color = ?2 WHERE id = ?1", (id, color))?;
    }
    let mut insert_speaker = db.prepare_cached(
        "INSERT INTO speakers (id, meeting_id, name, renamed, color, merged_into)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name, renamed = excluded.renamed,
             color = excluded.color, merged_into = excluded.merged_into",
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
    // In this version two people may be one whom a later part tells apart.
    // Bounded, should a chain ever lead back to itself.
    for _ in 0..snapshot.speakers.len() {
        let moved = db.execute(
            "UPDATE transcript_segments SET speaker_id =
                 (SELECT merged_into FROM speakers WHERE id = speaker_id)
             WHERE meeting_id = ?1 AND speaker_id IN
                 (SELECT s.id FROM speakers s JOIN speakers t ON t.id = s.merged_into
                  WHERE s.meeting_id = ?1)
               AND track_index IN (SELECT track_index FROM meeting_tracks
                                   WHERE meeting_id = ?1 AND part >= ?2)",
            (meeting_id, held),
        )?;
        if moved == 0 {
            break;
        }
    }
    if snapshot.speech_model.is_some() {
        set_models(
            db,
            meeting_id,
            snapshot.speech_model.as_deref(),
            snapshot.speaker_model.as_deref(),
        )?;
    }
    Ok(())
}

fn set_models(
    db: &Connection,
    meeting_id: &str,
    speech: Option<&str>,
    speaker: Option<&str>,
) -> R<()> {
    db.execute(
        "UPDATE meetings SET speech_model = ?2, speaker_model = ?3 WHERE id = ?1",
        (meeting_id, speech, speaker),
    )?;
    Ok(())
}

/// Notes which models made the current transcript, and what they are called.
pub(crate) fn note_models(db: &Connection, meeting_id: &str, models: &UsedModels) -> R<()> {
    for model in [&models.speech, &models.speaker].into_iter().flatten() {
        if let Some(name) = &model.name {
            db.execute(
                "INSERT OR REPLACE INTO model_names (id, name) VALUES (?1, ?2)",
                (&model.id, name),
            )?;
        }
    }
    let id = |m: &Option<UsedModel>| m.as_ref().map(|m| m.id.clone());
    set_models(
        db,
        meeting_id,
        id(&models.speech).as_deref(),
        id(&models.speaker).as_deref(),
    )
}

fn model_names(db: &Connection) -> R<HashMap<String, String>> {
    let mut statement = db.prepare_cached("SELECT id, name FROM model_names")?;
    let rows = statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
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

pub(crate) fn exist(db: &Connection, meeting_id: &str) -> R<bool> {
    Ok(db.query_row(
        "SELECT EXISTS (SELECT 1 FROM transcript_versions WHERE meeting_id = ?1)",
        [meeting_id],
        |r| r.get(0),
    )?)
}

/// For meetings created before version history existed, capture their state
/// before the first edit so the original transcript is never lost.
pub(crate) fn ensure_original(db: &Connection, meeting_id: &str) -> R<()> {
    if exist(db, meeting_id)? {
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

/// Whether the newest version is what the meeting shows now. An undo changes
/// the transcript without adding a version.
pub(crate) fn is_saved(db: &Connection, meeting_id: &str) -> R<bool> {
    let newest: Option<Snapshot> = db
        .query_row(
            "SELECT snapshot FROM transcript_versions WHERE meeting_id = ?1
             ORDER BY id DESC LIMIT 1",
            [meeting_id],
            |r| json(r, 0),
        )
        .optional()?;
    let current = capture_snapshot(db, meeting_id)?;
    Ok(newest.is_some_and(|newest| newest.reads_like(&current)))
}

/// Appends a new version snapshot after an edit, a restore or a new
/// transcription.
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
            let names = model_names(db)?;
            let used = |id: Option<String>| {
                id.map(|id| UsedModel {
                    name: names.get(&id).cloned(),
                    id,
                })
            };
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
                    models: UsedModels {
                        speech: used(snapshot.speech_model),
                        speaker: used(snapshot.speaker_model),
                    },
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
