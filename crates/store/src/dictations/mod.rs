//! What was dictated into other apps, for people who want to find it again.
//! Few and not for long, as anything can be in it.

use crate::error::R;
use crate::meetings::found;
use crate::search::{fold, needle};
use crate::Store;
use md_types::{Dictation, Result};
use rusqlite::{OptionalExtension, Row, Transaction};

/// The oldest go when there are more.
pub const MOST: u32 = 500;
pub const DAYS: u32 = 30;
const DAY_MS: i64 = 86_400_000;

impl Store {
    /// `spoken` is the text before it was improved.
    pub fn add_dictation(
        &self,
        text: &str,
        spoken: &str,
        app: Option<&str>,
        now_ms: i64,
    ) -> Result<()> {
        let spoken = (spoken != text).then_some(spoken);
        let search = fold(&format!("{text}\n{}", spoken.unwrap_or_default()));
        self.0.write(|tx| {
            tx.execute(
                "INSERT INTO dictations (created_at_ms, app, text, spoken, text_search)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                (now_ms, app, text, spoken, search),
            )?;
            tx.execute(
                "DELETE FROM dictations WHERE id NOT IN
                    (SELECT id FROM dictations ORDER BY id DESC LIMIT ?1)",
                [MOST],
            )?;
            Ok(())
        })
    }

    /// The latest first. Blank query text matches everything.
    pub fn dictations(&self, query: Option<&str>) -> Result<Vec<Dictation>> {
        let needle = needle(query);
        self.0.read(|db| {
            let mut statement = db.prepare_cached(
                "SELECT id, created_at_ms, app, text, spoken FROM dictations
                 WHERE ?1 IS NULL OR instr(text_search, ?1) > 0 ORDER BY id DESC",
            )?;
            let rows = statement.query_map([&needle], entry)?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    /// The newest one, to paste it again after the app was opened.
    pub fn last_dictation(&self) -> Result<Option<Dictation>> {
        self.0.read(|db| {
            let mut statement = db.prepare_cached(
                "SELECT id, created_at_ms, app, text, spoken FROM dictations
                 ORDER BY id DESC LIMIT 1",
            )?;
            Ok(statement.query_row([], entry).optional()?)
        })
    }

    pub fn delete_dictation(&self, id: i64) -> Result<()> {
        self.0.write(|tx| {
            let rows = tx.execute("DELETE FROM dictations WHERE id = ?1", [id])?;
            found(rows)
        })?;
        self.0.truncate_wal()
    }

    pub fn clear_dictations(&self) -> Result<()> {
        self.0
            .write(|tx| Ok(tx.execute_batch("DELETE FROM dictations")?))?;
        self.0.truncate_wal()
    }

    /// Deletes those older than [`DAYS`], or than `days` if that is less.
    /// Returns whether there were any.
    pub fn expire_dictations(&self, now_ms: i64, days: Option<u32>) -> Result<bool> {
        let days = days.map_or(DAYS, |d| d.clamp(1, DAYS));
        let oldest = now_ms - i64::from(days) * DAY_MS;
        let expired = self.0.write(|tx| expire(tx, oldest))?;
        if expired {
            self.0.truncate_wal()?;
        }
        Ok(expired)
    }
}

fn entry(r: &Row) -> rusqlite::Result<Dictation> {
    Ok(Dictation {
        id: r.get(0)?,
        created_at_ms: r.get(1)?,
        app: r.get(2)?,
        text: r.get(3)?,
        spoken: r.get(4)?,
    })
}

fn expire(tx: &Transaction, oldest: i64) -> R<bool> {
    let rows = tx.execute("DELETE FROM dictations WHERE created_at_ms <= ?1", [oldest])?;
    Ok(rows > 0)
}
