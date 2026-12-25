//! Pictures and files kept with the notes of a meeting or with a quick note.

use super::document::Document;
use super::markdown;
use super::place::{Place, MEETING, QUICK};
use crate::attachment;
use crate::error::{invalid, R};
use crate::picture::Picture;
use crate::Store;
use md_types::{NoteFile, Result};
use rusqlite::Connection;
use std::sync::Arc;
use uuid::Uuid;

/// Kept for one meeting or quick note, including those taken out of it since
/// the application started.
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

/// Where a picture stands in the notes, without the picture itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedPicture {
    pub id: String,
    /// Text blocks before it, counted like [`Store::notes_blocks`].
    pub block: usize,
    pub media_type: String,
    pub bytes: u64,
}

/// A file as it was added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedNoteFile {
    /// Safe to use as a file name.
    pub name: String,
    pub media_type: String,
    pub data: Vec<u8>,
}

/// Fails when a document names something that was not kept for its owner.
pub(crate) fn check_exist(
    db: &Connection,
    place: &Place,
    owner: &str,
    document: &Document,
) -> R<()> {
    let named = [
        (place.pictures, "picture", &document.pictures),
        (place.files, "file", &document.files),
    ];
    let column = place.owner;
    for (table, thing, ids) in named {
        let mut find = db.prepare_cached(&format!(
            "SELECT 1 FROM {table} WHERE id = ?1 AND {column} = ?2"
        ))?;
        for id in ids {
            if !find.exists((id, owner))? {
                let message = format!("A {thing} in these notes is no longer available.");
                return Err(invalid(&message)
                    .with_action("Remove it and add it again.")
                    .into());
            }
        }
    }
    Ok(())
}

fn check_room(db: &Connection, place: &Place, owner: &str, pictures: bool) -> R<()> {
    (place.exists)(db, owner)?;
    let (table, most, things) = if pictures {
        (place.pictures, MAX_PICTURES, "pictures")
    } else {
        (place.files, MAX_FILES, "attached files")
    };
    let sql = format!("SELECT count(*) FROM {table} WHERE {} = ?1", place.owner);
    let kept: usize = db.query_row(&sql, [owner], |r| r.get(0))?;
    if kept < most {
        return Ok(());
    }
    Err(
        invalid(&format!("{} can have up to {most} {things}.", place.called))
            .with_action(place.make_room)
            .into(),
    )
}

/// The same for every place. What is public names the place.
impl Store {
    pub(crate) fn add_picture_to(
        &self,
        place: &Place,
        owner: &str,
        data: &[u8],
    ) -> Result<NoteFile> {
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
            check_room(tx, place, owner, true)?;
            tx.execute(
                &format!(
                    "INSERT INTO {} (id, {}, media_type, width, height, data)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    place.pictures, place.owner
                ),
                (
                    &id,
                    owner,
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

    pub(crate) fn picture_of(&self, place: &Place, owner: &str, id: &str) -> Result<NotePicture> {
        let sql = format!(
            "SELECT media_type, data FROM {} WHERE id = ?1 AND {} = ?2",
            place.pictures, place.owner
        );
        self.0.read(|db| {
            Ok(db.prepare_cached(&sql)?.query_row((id, owner), |r| {
                Ok(NotePicture {
                    media_type: r.get(0)?,
                    data: r.get(1)?,
                })
            })?)
        })
    }

    pub(crate) fn add_file_to(
        &self,
        place: &Place,
        owner: &str,
        name: &str,
        data: Vec<u8>,
    ) -> Result<NoteFile> {
        if Picture::read(&data).is_some() {
            return self.add_picture_to(place, owner, &data);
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
        self.0.read(|db| check_room(db, place, owner, false))?;
        let data = Arc::new(data);
        let text = attachment::text(format, &data);
        let id = Uuid::new_v4().to_string();
        self.0.write(|tx| {
            check_room(tx, place, owner, false)?;
            tx.execute(
                &format!(
                    "INSERT INTO {} (id, {}, name, media_type, bytes, text, data)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    place.files, place.owner
                ),
                (
                    &id,
                    owner,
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

    pub(crate) fn file_of(&self, place: &Place, owner: &str, id: &str) -> Result<SavedNoteFile> {
        let sql = format!(
            "SELECT name, media_type, data FROM {} WHERE id = ?1 AND {} = ?2",
            place.files, place.owner
        );
        self.0.read(|db| {
            Ok(db.prepare_cached(&sql)?.query_row((id, owner), |r| {
                Ok(SavedNoteFile {
                    name: r.get(0)?,
                    media_type: r.get(1)?,
                    data: r.get(2)?,
                })
            })?)
        })
    }

    pub(crate) fn file_name_of(&self, place: &Place, owner: &str, id: &str) -> Result<String> {
        let sql = format!(
            "SELECT name FROM {} WHERE id = ?1 AND {} = ?2",
            place.files, place.owner
        );
        self.0
            .read(|db| Ok(db.query_row(&sql, (id, owner), |r| r.get(0))?))
    }

    /// Removes pictures and files that neither a document, an earlier version
    /// nor a change that can be undone names. Only for when the store opens: no
    /// editor is open then that could bring one back.
    pub(crate) fn remove_unused_files(&self) -> Result<()> {
        let removed = self.0.write(|tx| {
            let mut removed = 0;
            for place in [&MEETING, &QUICK] {
                for table in [place.pictures, place.files] {
                    let mut sql = format!(
                        "DELETE FROM {table} WHERE NOT EXISTS
                             (SELECT 1 FROM message_changes c WHERE instr(c.undo, {table}.id) > 0)"
                    );
                    for (documents, column) in place.documents {
                        sql += &format!(
                            " AND NOT EXISTS (SELECT 1 FROM {documents} d
                                 WHERE d.{column} = {table}.{} AND instr(d.doc, {table}.id) > 0)",
                            place.owner
                        );
                    }
                    removed += tx.execute(&sql, [])?;
                }
            }
            Ok(removed)
        })?;
        if removed > 0 {
            self.0.truncate_wal()?;
        }
        Ok(())
    }
}

impl Store {
    /// Keeps a picture for the notes of a meeting. It becomes part of them
    /// when they are saved with a node that names it.
    pub fn add_note_picture(&self, meeting_id: &str, data: &[u8]) -> Result<NoteFile> {
        self.add_picture_to(&MEETING, meeting_id, data)
    }

    pub fn note_picture(&self, meeting_id: &str, id: &str) -> Result<NotePicture> {
        self.picture_of(&MEETING, meeting_id, id)
    }

    /// The pictures in the notes, in reading order.
    pub fn notes_pictures(&self, meeting_id: &str) -> Result<Vec<PlacedPicture>> {
        self.0.read(|db| {
            let doc = super::load(db, meeting_id)?;
            let named = doc.as_ref().map(markdown::pictures).unwrap_or_default();
            let mut find = db.prepare_cached(
                "SELECT media_type, length(data) FROM note_pictures
                 WHERE id = ?1 AND meeting_id = ?2",
            )?;
            let mut found = vec![];
            for (id, block) in named {
                let (media_type, bytes) =
                    find.query_row((&id, meeting_id), |r| Ok((r.get(0)?, r.get(1)?)))?;
                found.push(PlacedPicture {
                    id,
                    block,
                    media_type,
                    bytes,
                });
            }
            Ok(found)
        })
    }

    /// Keeps a picture or a file, whichever its content says it is. The text
    /// of a file is taken out now; one that cannot be read is kept without.
    pub fn add_note_file(&self, meeting_id: &str, name: &str, data: Vec<u8>) -> Result<NoteFile> {
        self.add_file_to(&MEETING, meeting_id, name, data)
    }

    pub fn note_file(&self, meeting_id: &str, id: &str) -> Result<SavedNoteFile> {
        self.file_of(&MEETING, meeting_id, id)
    }

    /// Name of a kept file, for asking where to save a copy.
    pub fn note_file_name(&self, meeting_id: &str, id: &str) -> Result<String> {
        self.file_name_of(&MEETING, meeting_id, id)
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
}
