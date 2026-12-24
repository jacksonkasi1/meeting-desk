//! What a quick note said before.

use super::{load, note, parsed, write, Kept};
use crate::error::{not_found, R};
use crate::notes::document::{self, Document};
use crate::notes::files;
use crate::notes::place::QUICK;
use crate::search::{one_line, opening};
use crate::store::now_ms;
use crate::Store;
use md_types::{QuickNote, QuickNoteVersionInfo, Result};
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

/// Kept for one note.
const MAX_VERSIONS: u32 = 50;
/// Without a reason of its own, one is kept only so often.
const EVERY_MS: i64 = 10 * 60 * 1000;
/// Characters shown of one.
const OPENING: usize = 90;

/// Whether the present state is to be kept before `new` replaces it.
pub(super) fn is_due(db: &Connection, now: &Kept, new: &Document) -> R<bool> {
    if now.doc.is_none() {
        return Ok(false);
    }
    let before: usize = db.query_row(
        "SELECT coalesce(sum(length(text)), 0) FROM quick_note_texts WHERE note_id = ?1",
        [&now.info.id],
        |r| r.get(0),
    )?;
    let after: usize = new.runs.iter().map(|run| run.chars().count()).sum();
    if new.blank || after * 2 < before {
        return Ok(true);
    }
    let last: Option<i64> = db.query_row(
        "SELECT max(kept_at_ms) FROM quick_note_versions WHERE note_id = ?1",
        [&now.info.id],
        |r| r.get(0),
    )?;
    Ok(now_ms() - last.unwrap_or(now.created_at_ms) > EVERY_MS)
}

/// Puts the present state into the history, unless it is empty or the newest
/// there already.
pub(super) fn keep(db: &Connection, now: &Kept) -> R<()> {
    let (id, Some(doc)) = (&now.info.id, &now.doc) else {
        return Ok(());
    };
    let newest: Option<(u32, String)> = db
        .prepare_cached(
            "SELECT version, doc FROM quick_note_versions WHERE note_id = ?1
             ORDER BY version DESC LIMIT 1",
        )?
        .query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let last = newest.as_ref().map_or(0, |n| n.0);
    if newest.is_some_and(|n| n.1 == *doc) {
        return Ok(());
    }
    let text: Option<String> = db
        .prepare_cached(
            "SELECT text FROM quick_note_texts WHERE note_id = ?1 ORDER BY position LIMIT 1",
        )?
        .query_row([id], |r| r.get(0))
        .optional()?;
    let excerpt = opening(&one_line(&text.unwrap_or_default()), OPENING);
    db.execute(
        "INSERT INTO quick_note_versions
             (note_id, version, saved_at_ms, kept_at_ms, excerpt, doc)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        (id, last + 1, now.info.updated_at_ms, now_ms(), excerpt, doc),
    )?;
    db.execute(
        "DELETE FROM quick_note_versions WHERE note_id = ?1 AND version + ?2 <= ?3",
        (id, MAX_VERSIONS, last + 1),
    )?;
    Ok(())
}

fn version(db: &Connection, id: &str, version: u32) -> R<Value> {
    (QUICK.exists)(db, id)?;
    let doc: Option<String> = db
        .prepare_cached("SELECT doc FROM quick_note_versions WHERE note_id = ?1 AND version = ?2")?
        .query_row((id, version), |r| r.get(0))
        .optional()?;
    Ok(parsed(&doc.ok_or_else(not_found)?)?)
}

impl Store {
    /// Newest first.
    pub fn quick_note_versions(&self, id: &str) -> Result<Vec<QuickNoteVersionInfo>> {
        self.0.read(|db| {
            (QUICK.exists)(db, id)?;
            let mut statement = db.prepare_cached(
                "SELECT version, saved_at_ms, excerpt FROM quick_note_versions
                 WHERE note_id = ?1 ORDER BY version DESC",
            )?;
            let rows = statement.query_map([id], |r| {
                Ok(QuickNoteVersionInfo {
                    version: r.get(0)?,
                    saved_at_ms: r.get(1)?,
                    excerpt: r.get(2)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    pub fn quick_note_version(&self, id: &str, number: u32) -> Result<Value> {
        self.0.read(|db| version(db, id, number))
    }

    /// Brings an earlier state back. The present one joins the history.
    pub fn restore_quick_note_version(&self, id: &str, number: u32) -> Result<QuickNote> {
        self.0.write(|tx| {
            // Before the limit can remove it.
            let document = document::check(&version(tx, id, number)?)?;
            files::check_exist(tx, &QUICK, id, &document)?;
            keep(tx, &load(tx, id)?)?;
            write(tx, id, &document)?;
            note(tx, id)
        })
    }
}
