//! Deleted meetings that can still be brought back. They keep everything, and
//! every other part of the store acts as if they were gone. See
//! docs/security.md.

mod clock;

pub use clock::Moment;

use crate::error::{not_found, state, R};
use crate::meetings::{self, found};
use crate::{maintenance, settings, Store};
use md_types::{Meeting, Result, TrashedMeeting};
use rusqlite::Connection;

const DAY_MS: i64 = 86_400_000;
/// How long a meeting stays in the Trash.
const KEPT_MS: i64 = 30 * DAY_MS;

/// Whether a meeting that exists is in the Trash.
pub(crate) fn holds(db: &Connection, id: &str) -> R<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM meetings WHERE id = ?1 AND trashed_at_ms IS NOT NULL)";
    Ok(db.prepare_cached(sql)?.query_row([id], |r| r.get(0))?)
}

/// Gives up what waits to be done for it.
fn withdraw(db: &Connection, id: &str) -> R<()> {
    let working: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM processing_jobs WHERE meeting_id = ?1 AND state IN
             ('preparing', 'transcribing', 'identifying_speakers', 'aligning'))",
        [id],
        |r| r.get(0),
    )?;
    if working {
        return Err(state("Processing has not stopped yet.")
            .with_action("Try again in a moment.")
            .into());
    }
    let waited = db.execute(
        "UPDATE processing_jobs SET state = 'cancelled', progress = NULL, remaining_ms = NULL
         WHERE meeting_id = ?1 AND state IN ('queued', 'interrupted')",
        [id],
    )?;
    if waited > 0 {
        // As after any cancelled job: an earlier transcript stays usable.
        db.execute(
            "UPDATE meetings SET status = CASE
                 WHEN NOT EXISTS (SELECT 1 FROM transcript_segments WHERE meeting_id = ?1)
                     THEN 'cancelled'
                 WHEN EXISTS (SELECT 1 FROM transcript_segments
                              WHERE meeting_id = ?1 AND review <> '[]') THEN 'needs_review'
                 ELSE 'ready' END
             WHERE id = ?1",
            [id],
        )?;
    }
    db.execute(
        "UPDATE summaries SET state = 'idle', error = NULL
         WHERE meeting_id = ?1 AND state = 'waiting'",
        [id],
    )?;
    db.execute(
        "UPDATE messages SET state = 'stopped'
         WHERE state IN ('waiting', 'reading', 'writing') AND instr(about, '\"' || ?1 || '\"') > 0",
        [id],
    )?;
    Ok(())
}

impl Store {
    /// Hides a meeting everywhere but in the Trash. Work that waits for it is
    /// cancelled; work that runs has to be stopped before.
    pub fn trash_meeting(&self, id: &str) -> Result<()> {
        self.0.write(|tx| {
            meetings::load(tx, id)?;
            withdraw(tx, id)?;
            let now = Moment::now();
            let count = clock::advance(tx, &now)?;
            tx.execute(
                "UPDATE meetings SET trashed_at_ms = ?2, trashed_count_ms = ?3 WHERE id = ?1",
                (id, now.wall_ms, count),
            )?;
            maintenance::record(tx, "meeting_trashed", Some(id), "")
        })
    }

    /// Brings a meeting back as it was, in its folder if that still exists.
    pub fn restore_meeting(&self, id: &str) -> Result<Meeting> {
        self.0.write(|tx| {
            found(tx.execute(
                "UPDATE meetings SET trashed_at_ms = NULL, trashed_count_ms = NULL
                 WHERE id = ?1 AND trashed_at_ms IS NOT NULL",
                [id],
            )?)?;
            maintenance::record(tx, "meeting_restored", Some(id), "")?;
            meetings::load(tx, id)
        })
    }

    /// Fails unless the meeting is in the Trash.
    pub fn check_trashed(&self, id: &str) -> Result<()> {
        match self.0.read(|db| holds(db, id))? {
            true => Ok(()),
            false => Err(not_found()),
        }
    }

    /// Those in the Trash, last deleted first.
    pub fn trash(&self) -> Result<Vec<TrashedMeeting>> {
        self.trash_at(&Moment::now())
    }

    pub fn trash_at(&self, now: &Moment) -> Result<Vec<TrashedMeeting>> {
        self.0.read(|db| {
            let count = clock::read(db, now)?;
            let by_age = settings::load(db)?.transcript_retention_days;
            let sql = format!(
                "SELECT {}, m.trashed_at_ms, m.trashed_count_ms FROM meetings m
                 WHERE m.trashed_at_ms IS NOT NULL
                 ORDER BY m.trashed_count_ms DESC, m.trashed_at_ms DESC, m.rowid DESC",
                meetings::COLUMNS
            );
            let mut statement = db.prepare_cached(&sql)?;
            let rows = statement.query_map([], |r| {
                let meeting = meetings::from_row(r)?;
                let mut left = KEPT_MS - (count - r.get::<_, i64>(16)?);
                // The age limit for all meetings can come first.
                if let Some(days) = by_age {
                    let end = meeting.created_at_ms + i64::from(days.max(1)) * DAY_MS;
                    left = left.min(end - now.wall_ms);
                }
                Ok(TrashedMeeting {
                    trashed_at_ms: r.get(15)?,
                    days_left: ((left.max(0) + DAY_MS - 1) / DAY_MS) as u32,
                    meeting,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    /// Notes how much time has passed and returns the meetings that were in
    /// the Trash for 30 days. Call it now and then, so that a wrong clock is
    /// noticed.
    pub fn expired_trash(&self, now: &Moment) -> Result<Vec<String>> {
        let any = "SELECT EXISTS (SELECT 1 FROM meetings WHERE trashed_at_ms IS NOT NULL)";
        if !self.0.read(|db| Ok(db.query_row(any, [], |r| r.get(0))?))? {
            return Ok(vec![]);
        }
        self.0.write(|tx| {
            let count = clock::advance(tx, now)?;
            let sql = "SELECT id FROM meetings
                       WHERE trashed_at_ms IS NOT NULL AND trashed_count_ms <= ?1";
            let mut statement = tx.prepare(sql)?;
            let rows = statement.query_map([count - KEPT_MS], |r| r.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    /// Those in the Trash, for the rules that remove audio and old meetings.
    pub fn trashed_meetings(&self) -> Result<Vec<Meeting>> {
        Ok(self.trash()?.into_iter().map(|t| t.meeting).collect())
    }
}
