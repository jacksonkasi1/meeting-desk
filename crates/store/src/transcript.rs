use crate::db::{json, to_json};
use crate::error::{invalid, R};
use crate::meetings::{self, clean_name, load_tracks};
use crate::search::fold;
use crate::{live_words, versions, Store};
use md_types::{
    AppError, ErrorCode, Meeting, Result, ReviewReason, Segment, Speaker, Transcript, UsedModel,
    UsedModels,
};
use rusqlite::{params, Connection, Row};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct NewSpeaker {
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct NewSegment {
    pub track_index: u32,
    pub start_ms: i64,
    pub end_ms: i64,
    /// Position in the speakers saved with it.
    pub speaker: Option<usize>,
    pub text: String,
    pub language: Option<String>,
    pub review: Vec<ReviewReason>,
}

const SEGMENT: &str =
    "SELECT id, track_index, start_ms, end_ms, speaker_id, original_speaker_id, text,
    edited, language, review, meeting_id FROM transcript_segments";

fn segment_from_row(r: &Row) -> rusqlite::Result<Segment> {
    Ok(Segment {
        id: r.get(0)?,
        track_index: r.get(1)?,
        start_ms: r.get(2)?,
        end_ms: r.get(3)?,
        speaker_id: r.get(4)?,
        original_speaker_id: r.get(5)?,
        text: r.get(6)?,
        edited: r.get(7)?,
        language: r.get(8)?,
        review: json(r, 9)?,
    })
}

/// A segment with its meeting's id.
pub(crate) fn load_segment(db: &Connection, id: &str) -> R<(String, Segment)> {
    Ok(db
        .prepare_cached(&format!(
            "{SEGMENT} WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM meetings m
                 WHERE m.id = meeting_id AND m.trashed_at_ms IS NOT NULL)"
        ))?
        .query_row([id], |r| Ok((r.get(10)?, segment_from_row(r)?)))?)
}

pub(crate) fn load_segments(db: &Connection, meeting_id: &str) -> R<Vec<Segment>> {
    let mut statement = db.prepare_cached(&format!(
        "{SEGMENT} WHERE meeting_id = ?1 ORDER BY start_ms, position"
    ))?;
    let rows = statement.query_map([meeting_id], segment_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn load_speakers(db: &Connection, meeting_id: &str) -> R<Vec<Speaker>> {
    let mut statement = db.prepare_cached(
        "SELECT s.id, s.name, s.renamed, s.color, count(g.id), coalesce(sum(g.end_ms - g.start_ms), 0)
         FROM speakers s LEFT JOIN transcript_segments g ON g.speaker_id = s.id
         WHERE s.meeting_id = ?1 AND s.merged_into IS NULL
         GROUP BY s.id ORDER BY s.color",
    )?;
    let rows = statement.query_map([meeting_id], |r| {
        Ok(Speaker {
            id: r.get(0)?,
            name: r.get(1)?,
            renamed: r.get(2)?,
            color: r.get(3)?,
            segment_count: r.get(4)?,
            speech_ms: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Whether a new transcript is exactly the one the meeting already has, made
/// by the same models.
fn is_same(
    db: &Connection,
    meeting: &Meeting,
    speakers: &[NewSpeaker],
    segments: &[NewSegment],
    models: &UsedModels,
) -> R<bool> {
    let id = |m: &Option<UsedModel>| m.as_ref().map(|m| m.id.clone());
    if (&meeting.speech_model, &meeting.speaker_model)
        != (&id(&models.speech), &id(&models.speaker))
    {
        return Ok(false);
    }
    let old_speakers = load_speakers(db, &meeting.id)?;
    let old = load_segments(db, &meeting.id)?;
    let mut new: Vec<_> = segments.iter().collect();
    new.sort_by_key(|s| s.start_ms);
    let same = |(old, new): (&Segment, &&NewSegment)| {
        let speaker = |s: &String| old_speakers.iter().position(|o| o.id == *s);
        (old.track_index, old.start_ms, old.end_ms) == (new.track_index, new.start_ms, new.end_ms)
            && old.speaker_id.as_ref().and_then(speaker) == new.speaker
            && (&old.text, &old.language) == (&new.text, &new.language)
    };
    Ok(!old.is_empty()
        && old.len() == new.len()
        && old_speakers.len() == speakers.len()
        && old_speakers
            .iter()
            .zip(speakers)
            .all(|(o, n)| o.name == n.name)
        && old.iter().zip(&new).all(same))
}

impl Store {
    /// Saves a new transcript in place of any earlier one, which stays in the
    /// version history with its edits. The same transcript from the same models
    /// changes nothing. If anything fails the earlier transcript is unchanged.
    pub fn replace_transcript(
        &self,
        meeting_id: &str,
        speakers: &[NewSpeaker],
        segments: &[NewSegment],
        models: &UsedModels,
    ) -> Result<()> {
        self.0.write(|tx| {
            let meeting = meetings::load(tx, meeting_id)?;
            if !segments.is_empty() {
                // The draft heard while recording gives way to these words.
                live_words::clear(tx, meeting_id)?;
            }
            if is_same(tx, &meeting, speakers, segments, models)? {
                return Ok(());
            }
            versions::ensure_original(tx, meeting_id)?;
            let has_history = versions::exist(tx, meeting_id)?;
            if has_history && !versions::is_saved(tx, meeting_id)? {
                versions::record_version(tx, meeting_id, "Before transcribing again")?;
            }
            for table in ["transcript_revisions", "transcript_segments", "speakers"] {
                tx.execute(&format!("DELETE FROM {table} WHERE meeting_id = ?1"), [meeting_id])?;
            }
            let mut ids = Vec::with_capacity(speakers.len());
            for (color, speaker) in speakers.iter().enumerate() {
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO speakers (id, meeting_id, name, color) VALUES (?1, ?2, ?3, ?4)",
                    (&id, meeting_id, clean_name(&speaker.name)?, color),
                )?;
                ids.push(id);
            }
            let mut insert = tx.prepare_cached(
                "INSERT INTO transcript_segments (id, meeting_id, position, track_index, start_ms, end_ms,
                     speaker_id, original_speaker_id, text, text_search, language, review)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, ?9, ?10, ?11)",
            )?;
            for (position, s) in segments.iter().enumerate() {
                let speaker = match s.speaker {
                    Some(i) => Some(ids.get(i).ok_or_else(|| invalid("A passage has an unknown speaker."))?),
                    None => None,
                };
                if s.start_ms < 0 || s.end_ms < s.start_ms {
                    return Err(invalid("A passage has unusable times.").into());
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
            versions::note_models(tx, meeting_id, models)?;
            if has_history {
                versions::record_version(tx, meeting_id, "Transcribed again")?;
            } else if !segments.is_empty() {
                versions::record_original(tx, meeting_id, meeting.created_at_ms)?;
            }
            Ok(())
        })
    }

    pub fn transcript(&self, meeting_id: &str) -> Result<Transcript> {
        self.0.read(|db| {
            // One snapshot, so an edit cannot land between the queries.
            let db = db.unchecked_transaction()?;
            Ok(Transcript {
                meeting: meetings::load(&db, meeting_id)?,
                tracks: load_tracks(&db, meeting_id)?,
                speakers: load_speakers(&db, meeting_id)?,
                segments: load_segments(&db, meeting_id)?,
                can_undo: db.query_row(
                    "SELECT EXISTS (SELECT 1 FROM transcript_revisions WHERE meeting_id = ?1)",
                    [meeting_id],
                    |r| r.get(0),
                )?,
            })
        })
    }

    /// One passage and the id of its meeting.
    pub fn segment(&self, id: &str) -> Result<(String, Segment)> {
        self.0.read(|db| load_segment(db, id))
    }

    /// Passages of a meeting, also of one in the Trash.
    pub fn passage_count(&self, meeting_id: &str) -> Result<usize> {
        let sql = "SELECT count(*) FROM transcript_segments WHERE meeting_id = ?1";
        self.0
            .read(|db| Ok(db.query_row(sql, [meeting_id], |r| r.get(0))?))
    }

    /// Reads the saved transcript back through a new connection. Call before
    /// destroying the audio it was made from. Also for one in the Trash.
    pub fn verify_transcript(&self, meeting_id: &str, expected_segments: usize) -> Result<()> {
        let db = self.0.fresh_connection()?;
        if load_segments(&db, meeting_id)?.len() == expected_segments {
            Ok(())
        } else {
            Err(AppError::new(
                ErrorCode::Internal,
                "The saved transcript is not complete.",
            ))
        }
    }
}
