//! What a person writes about a meeting. It stays until the meeting itself is
//! deleted, whatever happens to the audio or the transcript.

pub(crate) mod document;
mod files;
pub(crate) mod links;
pub(crate) mod markdown;

pub use files::{NotePicture, SavedNoteFile, MAX_NOTE_FILE_BYTES, MAX_PICTURE_BYTES};

use crate::db::json;
use crate::error::R;
use crate::meetings;
use crate::search::{excerpt, fold};
use crate::Store;
use document::Document;
use md_types::{NotesDocument, Result};
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

/// The first piece of the notes that matches, as one line.
pub(crate) fn first_match(db: &Connection, meeting_id: &str, needle: &str) -> R<Option<String>> {
    let text = db
        .prepare_cached(
            "SELECT text FROM note_texts WHERE meeting_id = ?1 AND instr(text_search, ?2) > 0
             ORDER BY position LIMIT 1",
        )?
        .query_row((meeting_id, needle), |r| r.get::<_, String>(0))
        .optional()?;
    Ok(text.map(|t| {
        let line = t.split_whitespace().collect::<Vec<_>>().join(" ");
        excerpt(&line, needle)
    }))
}

/// Checks notes that are kept for later, such as for undoing a change. Null
/// stands for none.
pub(crate) fn check_kept(doc: &Value) -> Result<()> {
    document::check_or_none(doc).map(|_| ())
}

fn load(db: &Connection, meeting_id: &str) -> R<Option<Value>> {
    meetings::load(db, meeting_id)?;
    Ok(db
        .prepare_cached("SELECT doc FROM notes WHERE meeting_id = ?1")?
        .query_row([meeting_id], |r| json(r, 0))
        .optional()?)
}

/// Replaces the notes of a meeting and what search finds in them.
pub(crate) fn write_document(db: &Connection, meeting_id: &str, document: &Document) -> R<()> {
    for table in ["notes", "note_texts"] {
        db.execute(
            &format!("DELETE FROM {table} WHERE meeting_id = ?1"),
            [meeting_id],
        )?;
    }
    if document.blank {
        return Ok(());
    }
    db.execute(
        "INSERT INTO notes (meeting_id, doc) VALUES (?1, ?2)",
        (meeting_id, &document.json),
    )?;
    let mut insert = db.prepare_cached(
        "INSERT INTO note_texts (meeting_id, position, text, text_search) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (position, text) in document.runs.iter().enumerate() {
        insert.execute((meeting_id, position, text, fold(text)))?;
    }
    Ok(())
}

impl Store {
    pub fn notes_document(&self, meeting_id: &str) -> Result<NotesDocument> {
        self.0.read(|db| {
            Ok(NotesDocument {
                meeting_id: meeting_id.to_owned(),
                doc: load(db, meeting_id)?,
            })
        })
    }

    /// Replaces all notes of a meeting, with none if `doc` is null. Refuses a document with anything that
    /// is not listed in docs/notes.md. Pictures and files that are no longer
    /// named stay for now, so that an editor can undo.
    pub fn save_notes_document(&self, meeting_id: &str, doc: &Value) -> Result<()> {
        let document = document::check_or_none(doc)?;
        self.0.write(|tx| {
            meetings::load(tx, meeting_id)?;
            files::check_exist(tx, meeting_id, &document)?;
            write_document(tx, meeting_id, &document)
        })
    }

    /// Markdown of each text block, at the position `NotesSpot` calls it by.
    pub fn notes_blocks(&self, meeting_id: &str) -> Result<Vec<String>> {
        let doc = self.0.read(|db| load(db, meeting_id))?;
        Ok(doc.as_ref().map(markdown::blocks).unwrap_or_default())
    }
}
