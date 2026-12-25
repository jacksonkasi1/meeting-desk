//! Summaries, and which of them still have to be written.

mod document;
mod edits;
mod patch;

pub(crate) use document::content;
pub(crate) use edits::{about, first_match, load, save, Kept};

use crate::db::{json, to_json};
use crate::error::R;
use crate::meetings::{self, clean_name, set_title, TitleSource};
use crate::transcript::{load_segments, load_speakers};
use crate::Store;
use md_types::{
    AppError, MeetingSummary, Result, Summary, SummaryBacklog, SummaryState, Transcript,
};
use rusqlite::{Connection, OptionalExtension};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingSummary {
    pub meeting_id: String,
    /// A person asked for it, so they are told when it cannot be written.
    pub asked: bool,
    /// Asked for together with all others, not one by one.
    pub backlog: bool,
}

/// What became of a summary that was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedSummary {
    /// Nobody wants it any more.
    Dropped,
    /// At least one of the summary and the title.
    Kept { titled: bool },
}

/// Leaves waiting. An earlier summary stays.
fn settle(db: &Connection, meeting_id: &str, error: Option<&AppError>) -> R<()> {
    let state = if error.is_some() { "failed" } else { "idle" };
    db.execute(
        "UPDATE summaries SET state = ?2, error = ?3 WHERE meeting_id = ?1 AND state = 'waiting'",
        (meeting_id, state, error.map(to_json).transpose()?),
    )?;
    Ok(())
}

fn is_edited(db: &Connection, meeting_id: &str) -> R<bool> {
    Ok(load(db, meeting_id)?.is_some_and(|s| s.doc.is_some()))
}

/// Whether the words and names are still those that were summarised.
fn unchanged(db: &Connection, read: &Transcript) -> R<bool> {
    let id = &read.meeting.id;
    let speakers = load_speakers(db, id)?;
    let segments = load_segments(db, id)?;
    Ok(speakers.len() == read.speakers.len()
        && segments.len() == read.segments.len()
        && speakers
            .iter()
            .zip(&read.speakers)
            .all(|(a, b)| (&a.id, &a.name) == (&b.id, &b.name))
        && segments
            .iter()
            .zip(&read.segments)
            .all(|(a, b)| (&a.text, &a.speaker_id) == (&b.text, &b.speaker_id)))
}

/// Meetings with at least `letters` letters, but neither a summary nor one on
/// its way, newest first. One being transcribed gets new words soon.
fn without_summary(db: &Connection, letters: usize) -> R<Vec<String>> {
    let mut meetings = db.prepare_cached(
        "SELECT m.id FROM meetings m
         LEFT JOIN summaries s ON s.meeting_id = m.id
         WHERE (s.meeting_id IS NULL OR (s.content IS NULL AND s.state <> 'waiting'))
           AND m.trashed_at_ms IS NULL
           AND m.status NOT IN ('recording', 'queued', 'processing')
         ORDER BY m.created_at_ms DESC, m.rowid DESC",
    )?;
    let ids = meetings.query_map([], |r| r.get::<_, String>(0))?;
    let ids = ids.collect::<rusqlite::Result<Vec<_>>>()?;
    // Read only until there are enough letters, which a few passages have: a
    // library without summaries would otherwise be read whole for one number.
    let mut texts = db.prepare("SELECT text FROM transcript_segments WHERE meeting_id = ?1")?;
    let mut found = Vec::new();
    for id in ids {
        let mut rows = texts.query([&id])?;
        let mut counted = 0;
        while let Some(row) = rows.next()? {
            let text = row.get_ref(0)?.as_str().map_err(rusqlite::Error::from)?;
            counted += text.chars().filter(|c| c.is_alphanumeric()).count();
            if counted >= letters {
                found.push(id);
                break;
            }
        }
    }
    Ok(found)
}

impl Store {
    pub fn summary(&self, meeting_id: &str) -> Result<MeetingSummary> {
        self.0.read(|db| {
            meetings::load(db, meeting_id)?;
            let state = db
                .prepare_cached("SELECT state, error FROM summaries WHERE meeting_id = ?1")?
                .query_row([meeting_id], |r| {
                    Ok(match r.get_ref(0)?.as_str()? {
                        "waiting" => SummaryState::Waiting,
                        "failed" => SummaryState::Failed { error: json(r, 1)? },
                        _ => SummaryState::Idle,
                    })
                })
                .optional()?;
            let summary = load(db, meeting_id)?;
            let summary = summary.map(|s| s.summary(db, meeting_id)).transpose()?;
            Ok(MeetingSummary {
                meeting_id: meeting_id.to_owned(),
                state: state.unwrap_or(SummaryState::Idle),
                summary,
            })
        })
    }

    /// Adds a meeting to those waiting for a summary. One that waits already
    /// keeps its place.
    pub fn queue_summary(&self, meeting_id: &str, asked: bool) -> Result<()> {
        self.0.write(|tx| {
            meetings::load(tx, meeting_id)?;
            tx.execute(
                "INSERT INTO summaries (meeting_id, state, asked, position)
                 VALUES (?1, 'waiting', ?2, (SELECT coalesce(max(position), 0) + 1 FROM summaries))
                 ON CONFLICT (meeting_id) DO UPDATE SET
                     asked = excluded.asked OR (state = 'waiting' AND asked),
                     position = iif(state = 'waiting', position, excluded.position),
                     state = 'waiting', error = NULL, backlog = 0",
                (meeting_id, asked),
            )?;
            Ok(())
        })
    }

    /// Queues every meeting that never had a summary and in which at least
    /// `letters` letters were said, newest first. Returns how many there were.
    pub fn queue_backlog(&self, letters: usize) -> Result<u32> {
        self.0.write(|tx| {
            let missing = without_summary(tx, letters)?;
            let mut queue = tx.prepare_cached(
                "INSERT INTO summaries (meeting_id, state, asked, backlog, position)
                 VALUES (?1, 'waiting', 1, 1, (SELECT coalesce(max(position), 0) + 1 FROM summaries))
                 ON CONFLICT (meeting_id) DO UPDATE SET
                     asked = 1, backlog = 1, position = excluded.position,
                     state = 'waiting', error = NULL",
            )?;
            for id in &missing {
                queue.execute([id])?;
            }
            Ok(missing.len() as u32)
        })
    }

    /// Those asked for all together are not going to be written after all.
    pub fn drop_backlog(&self) -> Result<()> {
        self.0.write(|tx| {
            tx.execute(
                "UPDATE summaries SET state = 'idle', error = NULL
                 WHERE state = 'waiting' AND backlog",
                [],
            )?;
            Ok(())
        })
    }

    pub fn summary_backlog(&self, letters: usize) -> Result<SummaryBacklog> {
        self.0.read(|db| {
            Ok(SummaryBacklog {
                missing: without_summary(db, letters)?.len() as u32,
                waiting: db.query_row(
                    "SELECT count(*) FROM summaries WHERE state = 'waiting' AND backlog",
                    [],
                    |r| r.get(0),
                )?,
            })
        })
    }

    /// What is known now about a meeting that still waits. A person may have
    /// asked for its summary since it was chosen, or given it up.
    pub fn waiting_summary(&self, meeting_id: &str) -> Result<Option<WaitingSummary>> {
        self.0.read(|db| {
            Ok(db
                .prepare_cached(
                    "SELECT asked, backlog FROM summaries WHERE meeting_id = ?1 AND state = 'waiting'",
                )?
                .query_row([meeting_id], |r| {
                    Ok(WaitingSummary {
                        meeting_id: meeting_id.to_owned(),
                        asked: r.get(0)?,
                        backlog: r.get(1)?,
                    })
                })
                .optional()?)
        })
    }

    /// The next one to write. Those a person asked for one by one come first,
    /// those asked for all together last.
    pub fn next_summary(&self) -> Result<Option<WaitingSummary>> {
        self.0.read(|db| {
            Ok(db
                .prepare_cached(
                    "SELECT meeting_id, asked, backlog FROM summaries WHERE state = 'waiting'
                     ORDER BY backlog, asked DESC, position LIMIT 1",
                )?
                .query_row([], |r| {
                    Ok(WaitingSummary {
                        meeting_id: r.get(0)?,
                        asked: r.get(1)?,
                        backlog: r.get(2)?,
                    })
                })
                .optional()?)
        })
    }

    /// It is not going to be written after all.
    pub fn drop_summary_request(&self, meeting_id: &str) -> Result<()> {
        self.0.write(|tx| settle(tx, meeting_id, None))
    }

    pub fn fail_summary(&self, meeting_id: &str, error: &AppError) -> Result<()> {
        self.0.write(|tx| settle(tx, meeting_id, Some(error)))
    }

    /// Saves what was written from `read`, unless it is no longer wanted. The
    /// title is used only where no person has chosen one. Without `automatic`
    /// the summary itself is kept only if a person asked for it. The one it
    /// replaces can be brought back, and one that a person changed is replaced
    /// only when they asked.
    pub fn save_summary(
        &self,
        read: &Transcript,
        summary: &Summary,
        title: Option<&str>,
        automatic: bool,
    ) -> Result<SavedSummary> {
        let id = &read.meeting.id;
        let title = title.map(clean_name).transpose()?;
        self.0.write(|tx| {
            let asked: Option<bool> = tx
                .query_row(
                    "SELECT asked FROM summaries WHERE meeting_id = ?1 AND state = 'waiting'",
                    [id],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(asked) = asked else {
                return Ok(SavedSummary::Dropped);
            };
            settle(tx, id, None)?;
            if asked || automatic && !is_edited(tx, id)? {
                edits::replace(tx, id, summary, !unchanged(tx, read)?)?;
            }
            let titled = match title {
                Some(title) => set_title(tx, id, title, TitleSource::Automatic)?,
                None => false,
            };
            Ok(SavedSummary::Kept { titled })
        })
    }
}
