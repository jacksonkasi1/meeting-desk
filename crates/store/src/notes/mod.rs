//! What a person writes about a meeting. It stays until the meeting itself is
//! deleted, whatever happens to the audio or the transcript.

pub(crate) mod document;
pub(crate) mod files;
pub(crate) mod links;
pub(crate) mod markdown;
pub(crate) mod place;

pub use files::{
    NotePicture, PlacedPicture, SavedNoteFile, MAX_NOTE_FILE_BYTES, MAX_PICTURE_BYTES,
};

use crate::db::json;
use crate::error::R;
use crate::meetings;
use crate::search::{excerpt, fold, one_line};
use crate::Store;
use document::Document;
use md_types::{NotesDocument, Result};
use place::{Place, MEETING};
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

/// The first stretch of text that matches.
pub(crate) fn matching(
    db: &Connection,
    place: &Place,
    owner: &str,
    needle: &str,
) -> R<Option<String>> {
    let Place {
        texts,
        owner: column,
        ..
    } = place;
    Ok(db
        .prepare_cached(&format!(
            "SELECT text FROM {texts} WHERE {column} = ?1 AND instr(text_search, ?2) > 0
             ORDER BY position LIMIT 1"
        ))?
        .query_row((owner, needle), |r| r.get(0))
        .optional()?)
}

/// The first piece of a meeting's notes that matches, as one line.
pub(crate) fn first_match(db: &Connection, meeting_id: &str, needle: &str) -> R<Option<String>> {
    let text = matching(db, &MEETING, meeting_id, needle)?;
    Ok(text.map(|t| excerpt(&one_line(&t), needle)))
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

/// Markdown of each text block.
pub(crate) fn blocks(db: &Connection, meeting_id: &str) -> R<Vec<String>> {
    let doc = load(db, meeting_id)?;
    Ok(doc.as_ref().map(markdown::blocks).unwrap_or_default())
}

/// Replaces what search finds in a document.
pub(crate) fn write_texts(db: &Connection, place: &Place, owner: &str, runs: &[String]) -> R<()> {
    let Place {
        texts,
        owner: column,
        ..
    } = place;
    db.execute(&format!("DELETE FROM {texts} WHERE {column} = ?1"), [owner])?;
    let mut insert = db.prepare_cached(&format!(
        "INSERT INTO {texts} ({column}, position, text, text_search) VALUES (?1, ?2, ?3, ?4)"
    ))?;
    for (position, text) in runs.iter().enumerate() {
        insert.execute((owner, position, text, fold(text)))?;
    }
    Ok(())
}

/// Replaces the notes of a meeting and what search finds in them.
pub(crate) fn write_document(db: &Connection, meeting_id: &str, document: &Document) -> R<()> {
    db.execute("DELETE FROM notes WHERE meeting_id = ?1", [meeting_id])?;
    if !document.blank {
        db.execute(
            "INSERT INTO notes (meeting_id, doc) VALUES (?1, ?2)",
            (meeting_id, &document.json),
        )?;
    }
    write_texts(db, &MEETING, meeting_id, &document.runs)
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
            files::check_exist(tx, &MEETING, meeting_id, &document)?;
            write_document(tx, meeting_id, &document)
        })
    }

    /// Markdown of each text block, at the position `NotesSpot` calls it by.
    pub fn notes_blocks(&self, meeting_id: &str) -> Result<Vec<String>> {
        self.0.read(|db| blocks(db, meeting_id))
    }
}
