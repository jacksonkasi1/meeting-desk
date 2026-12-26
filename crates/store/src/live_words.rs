//! The words heard while a meeting was recorded. A draft: kept from the
//! moment they are heard, and gone when the transcript is written.

use crate::db::{json, to_json};
use crate::error::R;
use crate::meetings;
use crate::search::fold;
use crate::Store;
use md_types::{LiveLine, Result};
use rusqlite::Connection;

/// Lines saved in one transaction, so that a recording never waits long for
/// the database.
const AT_ONCE: usize = 256;

/// The transcript has its words now.
pub(crate) fn clear(db: &Connection, meeting_id: &str) -> R<()> {
    db.execute("DELETE FROM live_words WHERE meeting_id = ?1", [meeting_id])?;
    Ok(())
}

impl Store {
    /// Saves lines that are new or have changed, by their `id`. A line
    /// without text is removed.
    pub fn save_live_words(&self, meeting_id: &str, lines: &[LiveLine]) -> Result<()> {
        for part in lines.chunks(AT_ONCE) {
            self.0.write(|tx| {
                meetings::load(tx, meeting_id)?;
                let mut save = tx.prepare_cached(
                    "INSERT INTO live_words (meeting_id, line, start_ms, text, text_search, speaker)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT (meeting_id, line) DO UPDATE SET start_ms = excluded.start_ms,
                         text = excluded.text, text_search = excluded.text_search,
                         speaker = excluded.speaker",
                )?;
                let mut remove = tx
                    .prepare_cached("DELETE FROM live_words WHERE meeting_id = ?1 AND line = ?2")?;
                for line in part {
                    if line.text.trim().is_empty() {
                        remove.execute((meeting_id, line.id))?;
                        continue;
                    }
                    let speaker = line.speaker.as_ref().map(to_json).transpose()?;
                    save.execute((
                        meeting_id,
                        line.id,
                        line.start_ms,
                        &line.text,
                        fold(&line.text),
                        speaker,
                    ))?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    /// In the order spoken. Empty once the transcript is written.
    pub fn live_words(&self, meeting_id: &str) -> Result<Vec<LiveLine>> {
        self.0.read(|db| {
            let mut statement = db.prepare_cached(
                "SELECT line, start_ms, text, speaker FROM live_words
                 WHERE meeting_id = ?1 ORDER BY line",
            )?;
            let rows = statement.query_map([meeting_id], |r| {
                Ok(LiveLine {
                    id: r.get(0)?,
                    start_ms: r.get(1)?,
                    text: r.get(2)?,
                    settled: true,
                    speaker: match r.get_ref(3)? {
                        rusqlite::types::ValueRef::Null => None,
                        _ => Some(json(r, 3)?),
                    },
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    /// The first free line of a meeting: one that is recorded further may
    /// still have the lines of the part before.
    pub fn next_live_line(&self, meeting_id: &str) -> Result<u32> {
        self.0.read(|db| {
            let sql = "SELECT coalesce(max(line) + 1, 0) FROM live_words WHERE meeting_id = ?1";
            Ok(db.query_row(sql, [meeting_id], |r| r.get(0))?)
        })
    }

    /// For a transcription that has finished, whatever it found.
    pub fn clear_live_words(&self, meeting_id: &str) -> Result<()> {
        self.0.write(|tx| clear(tx, meeting_id))
    }
}
