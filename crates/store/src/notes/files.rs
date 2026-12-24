//! Pictures and files kept with the notes of a meeting.

use super::document::Document;
use crate::attachment;
use crate::error::{invalid, R};
use crate::meetings;
use crate::picture::Picture;
use crate::Store;
use md_types::{NoteFile, Result};
use rusqlite::Connection;
use std::sync::Arc;
use uuid::Uuid;

/// Kept for one meeting, including those taken out of its notes since the
/// application started.
const MAX_PICTURES: usize = 50;
const MAX_FILES: usize = 20;
/// Bytes in one picture and in one file.
pub const MAX_PICTURE_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_NOTE_FILE_BYTES: usize = 25 * 1024 * 1024;

/// A picture as it was added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotePicture {
    pub media_type: String,
    pub data: Vec<u8>,
}

/// A file as it was added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedNoteFile {
    /// Safe to use as a file name.
    pub name: String,
    pub media_type: String,
    pub data: Vec<u8>,
}

/// Fails when a document names something that was not kept for its meeting.
pub(super) fn check_exist(db: &Connection, meeting_id: &str, document: &Document) -> R<()> {
    let named = [
        ("note_pictures", "picture", &document.pictures),
        ("note_files", "file", &document.files),
    ];
    for (table, thing, ids) in named {
        let mut find = db.prepare_cached(&format!(
            "SELECT 1 FROM {table} WHERE id = ?1 AND meeting_id = ?2"
        ))?;
        for id in ids {
            if !find.exists((id, meeting_id))? {
                let message = format!("A {thing} in these notes is no longer available.");
                return Err(invalid(&message)
                    .with_action("Remove it and add it again.")
                    .into());
            }
        }
    }
    Ok(())
}

fn check_room(db: &Connection, table: &str, meeting_id: &str, most: usize) -> R<()> {
    meetings::load(db, meeting_id)?;
    let sql = format!("SELECT count(*) FROM {table} WHERE meeting_id = ?1");
    let kept: usize = db.query_row(&sql, [meeting_id], |r| r.get(0))?;
    if kept < most {
        return Ok(());
    }
    let things = if table == "note_files" {
        "attached files"
    } else {
        "pictures"
    };
    Err(
        invalid(&format!("A meeting can have up to {most} {things}."))
            .with_action("Remove some, then quit Meeting Desk and open it again to make room.")
            .into(),
    )
}

impl Store {
    /// Keeps a picture for the notes of a meeting. It becomes part of them
    /// when they are saved with a node that names it.
    pub fn add_note_picture(&self, meeting_id: &str, data: &[u8]) -> Result<NoteFile> {
        if data.len() > MAX_PICTURE_BYTES {
            return Err(invalid(
                "This picture is too large. Use one of up to 10 MB.",
            ));
        }
        let picture = Picture::read(data)
            .ok_or_else(|| invalid("Only PNG, JPEG, GIF and WebP pictures can be added."))?;
        if !picture.is_reasonable() {
            return Err(invalid(
                "This picture has too many pixels. Make it smaller and add it again.",
            ));
        }
        let id = Uuid::new_v4().to_string();
        self.0.write(|tx| {
            check_room(tx, "note_pictures", meeting_id, MAX_PICTURES)?;
            tx.execute(
                "INSERT INTO note_pictures (id, meeting_id, media_type, width, height, data)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (
                    &id,
                    meeting_id,
                    picture.media_type,
                    picture.width,
                    picture.height,
                    data,
                ),
            )?;
            Ok(())
        })?;
        Ok(NoteFile::Picture {
            id,
            width: picture.width,
            height: picture.height,
        })
    }

    pub fn note_picture(&self, meeting_id: &str, id: &str) -> Result<NotePicture> {
        self.0.read(|db| {
            Ok(db
                .prepare_cached(
                    "SELECT media_type, data FROM note_pictures WHERE id = ?1 AND meeting_id = ?2",
                )?
                .query_row((id, meeting_id), |r| {
                    Ok(NotePicture {
                        media_type: r.get(0)?,
                        data: r.get(1)?,
                    })
                })?)
        })
    }

    /// Keeps a picture or a file, whichever its content says it is. The text
    /// of a file is taken out now; one that cannot be read is kept without.
    pub fn add_note_file(&self, meeting_id: &str, name: &str, data: Vec<u8>) -> Result<NoteFile> {
        if Picture::read(&data).is_some() {
            return self.add_note_picture(meeting_id, &data);
        }
        if data.len() > MAX_NOTE_FILE_BYTES {
            return Err(invalid("This file is too large. Use one of up to 25 MB."));
        }
        if data.is_empty() {
            return Err(invalid("This file is empty."));
        }
        let name = attachment::clean_name(name);
        let format = attachment::Format::of(&name, &data).ok_or_else(|| {
            invalid("This kind of file cannot be attached.").with_action(
                "Use a picture, or a PDF, Word, PowerPoint, Excel, RTF, text, Markdown or CSV file.",
            )
        })?;
        // Before the work of reading it, and again when it is saved.
        self.0
            .read(|db| check_room(db, "note_files", meeting_id, MAX_FILES))?;
        let data = Arc::new(data);
        let text = attachment::text(format, &data);
        let id = Uuid::new_v4().to_string();
        self.0.write(|tx| {
            check_room(tx, "note_files", meeting_id, MAX_FILES)?;
            tx.execute(
                "INSERT INTO note_files (id, meeting_id, name, media_type, bytes, text, data)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                (
                    &id,
                    meeting_id,
                    &name,
                    format.media_type(),
                    data.len(),
                    text,
                    data.as_slice(),
                ),
            )?;
            Ok(())
        })?;
        Ok(NoteFile::Document {
            id,
            name,
            bytes: data.len() as u64,
        })
    }

    pub fn note_file(&self, meeting_id: &str, id: &str) -> Result<SavedNoteFile> {
        self.0.read(|db| {
            Ok(db
                .prepare_cached(
                    "SELECT name, media_type, data FROM note_files WHERE id = ?1 AND meeting_id = ?2",
                )?
                .query_row((id, meeting_id), |r| {
                    Ok(SavedNoteFile {
                        name: r.get(0)?,
                        media_type: r.get(1)?,
                        data: r.get(2)?,
                    })
                })?)
        })
    }

    /// Name and text of the files in the notes that have any, in the order
    /// they were added.
    pub fn attached_text(&self, meeting_id: &str) -> Result<Vec<(String, String)>> {
        self.0.read(|db| {
            let mut statement = db.prepare_cached(
                "SELECT f.name, f.text FROM note_files f
                 JOIN notes n ON n.meeting_id = f.meeting_id AND instr(n.doc, f.id) > 0
                 WHERE f.meeting_id = ?1 AND f.text IS NOT NULL ORDER BY f.rowid",
            )?;
            let rows = statement.query_map([meeting_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    /// Name of a kept file, for asking where to save a copy.
    pub fn note_file_name(&self, meeting_id: &str, id: &str) -> Result<String> {
        self.0.read(|db| {
            let sql = "SELECT name FROM note_files WHERE id = ?1 AND meeting_id = ?2";
            Ok(db.query_row(sql, (id, meeting_id), |r| r.get(0))?)
        })
    }

    /// Removes pictures and files that neither notes nor a change that can be
    /// undone name. Only for when the store opens: no editor is open then that
    /// could bring one back.
    pub(crate) fn remove_unused_files(&self) -> Result<()> {
        let removed = self.0.write(|tx| {
            let mut removed = 0;
            for table in ["note_pictures", "note_files"] {
                removed += tx.execute(
                    &format!(
                        "DELETE FROM {table} WHERE NOT EXISTS
                             (SELECT 1 FROM notes n WHERE n.meeting_id = {table}.meeting_id
                                  AND instr(n.doc, {table}.id) > 0)
                         AND NOT EXISTS
                             (SELECT 1 FROM message_changes c WHERE instr(c.undo, {table}.id) > 0)"
                    ),
                    [],
                )?;
            }
            Ok(removed)
        })?;
        if removed > 0 {
            self.0.truncate_wal()?;
        }
        Ok(())
    }
}
