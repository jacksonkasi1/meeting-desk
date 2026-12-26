//! The words of a part that was recorded after the transcript was written.
//! They are added behind it. Nothing of the transcript itself is touched, so
//! every correction, the undo history and the versions stay as they are.

use crate::audio::first_unwritten;
use crate::db::to_json;
use crate::error::{changed_since, invalid, R};
use crate::meetings::{self, clean_name};
use crate::search::fold;
use crate::transcript::NewSegment;
use crate::{versions, Store};
use md_types::{Result, UsedModels};
use rusqlite::{params, Connection};
use uuid::Uuid;

/// Who speaks in a new part.
#[derive(Debug, Clone)]
pub enum PartSpeaker {
    /// Someone the transcript already has, by id.
    Known(String),
    /// Someone it does not have yet, by name.
    New(String),
}

const STAGE: &str = "part";
const WRITTEN: &str = "written";

/// The ids of `speakers` in order. New ones are added after those there are.
fn speaker_ids(db: &Connection, meeting_id: &str, speakers: &[PartSpeaker]) -> R<Vec<String>> {
    let mut color: u32 = db.query_row(
        "SELECT coalesce(max(color) + 1, 0) FROM speakers WHERE meeting_id = ?1",
        [meeting_id],
        |r| r.get(0),
    )?;
    let mut ids = Vec::with_capacity(speakers.len());
    for speaker in speakers {
        ids.push(match speaker {
            PartSpeaker::Known(id) => {
                let known: bool = db.query_row(
                    "SELECT EXISTS (SELECT 1 FROM speakers
                         WHERE id = ?1 AND meeting_id = ?2 AND merged_into IS NULL)",
                    (id, meeting_id),
                    |r| r.get(0),
                )?;
                if !known {
                    // Merged or removed while the part was being written.
                    return Err(changed_since().into());
                }
                id.clone()
            }
            PartSpeaker::New(name) => {
                let id = Uuid::new_v4().to_string();
                db.execute(
                    "INSERT INTO speakers (id, meeting_id, name, color) VALUES (?1, ?2, ?3, ?4)",
                    (&id, meeting_id, clean_name(name)?, color),
                )?;
                color += 1;
                id
            }
        });
    }
    Ok(ids)
}

impl Store {
    /// Adds the words of the unwritten parts behind the transcript, as one
    /// more version of it. `speaker` of a passage is a position in `speakers`.
    /// Either all of it is saved or nothing, and it is saved once: the job
    /// that wrote it is marked, so that trying it again writes nothing twice.
    pub fn append_transcript(
        &self,
        job_id: &str,
        meeting_id: &str,
        speakers: &[PartSpeaker],
        segments: &[NewSegment],
        models: &UsedModels,
    ) -> Result<()> {
        self.0.write(|tx| {
            let meeting = meetings::load(tx, meeting_id)?;
            let Some(first) = first_unwritten(tx, meeting_id)? else {
                return Err(changed_since().into());
            };
            versions::ensure_original(tx, meeting_id)?;
            let has_history = versions::exist(tx, meeting_id)?;
            if has_history && !versions::is_saved(tx, meeting_id)? {
                versions::record_version(tx, meeting_id, "Before recording more")?;
            }
            let ids = speaker_ids(tx, meeting_id, speakers)?;
            let after: i64 = tx.query_row(
                "SELECT coalesce(max(position) + 1, 0) FROM transcript_segments
                 WHERE meeting_id = ?1",
                [meeting_id],
                |r| r.get(0),
            )?;
            let mut is_new = tx.prepare_cached(
                "SELECT EXISTS (SELECT 1 FROM meeting_tracks
                     WHERE meeting_id = ?1 AND track_index = ?2 AND part >= ?3)",
            )?;
            let mut insert = tx.prepare_cached(
                "INSERT INTO transcript_segments (id, meeting_id, position, track_index, start_ms,
                     end_ms, speaker_id, original_speaker_id, text, text_search, language, review)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9, ?10, ?11)",
            )?;
            for (position, s) in (after..).zip(segments) {
                let speaker = match s.speaker {
                    Some(i) => Some(
                        ids.get(i)
                            .ok_or_else(|| invalid("A passage has an unknown speaker."))?,
                    ),
                    None => None,
                };
                if s.start_ms < 0 || s.end_ms < s.start_ms {
                    return Err(invalid("A passage has unusable times.").into());
                }
                // Never a passage on a track the transcript was written from.
                if !is_new.query_row((meeting_id, s.track_index, first), |r| r.get(0))? {
                    return Err(invalid("A passage is not of the new part.").into());
                }
                insert.execute(params![
                    Uuid::new_v4().to_string(),
                    meeting_id,
                    position,
                    s.track_index,
                    s.start_ms,
                    s.end_ms,
                    speaker,
                    s.text,
                    fold(&s.text),
                    s.language,
                    to_json(&s.review)?
                ])?;
            }
            // Before the version is saved, which says how many parts it holds.
            tx.execute(
                "DELETE FROM unwritten_parts WHERE meeting_id = ?1",
                [meeting_id],
            )?;
            if !segments.is_empty() {
                crate::live_words::clear(tx, meeting_id)?;
            }
            versions::note_models(tx, meeting_id, models)?;
            if has_history {
                versions::record_version(tx, meeting_id, "Recorded more")?;
            } else if !segments.is_empty() {
                versions::record_original(tx, meeting_id, meeting.created_at_ms)?;
            }
            let marked = tx.execute(
                "INSERT INTO processing_checkpoints (job_id, stage, key, value)
                 SELECT id, ?3, ?4, x'01' FROM processing_jobs WHERE id = ?1 AND meeting_id = ?2",
                (job_id, meeting_id, STAGE, WRITTEN),
            )?;
            meetings::found(marked)
        })
    }

    /// Whether this job has already added its part to the transcript. It has
    /// nothing left to do then, even if it is run again after a crash.
    pub fn part_is_written(&self, job_id: &str) -> Result<bool> {
        Ok(self.checkpoint(job_id, STAGE, WRITTEN)?.is_some())
    }
}
