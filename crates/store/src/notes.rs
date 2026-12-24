//! What a person writes about a meeting. It stays until the meeting itself is
//! deleted, whatever happens to the audio or the transcript.

use crate::error::{invalid, R};
use crate::meetings;
use crate::picture::Picture;
use crate::search::{excerpt, fold};
use crate::Store;
use md_types::{MeetingNotes, NoteBlock, Result};
use rusqlite::{Connection, OptionalExtension};
use uuid::Uuid;

/// Characters in the notes of one meeting.
const MAX_TEXT: usize = 200_000;
const MAX_BLOCKS: usize = 1000;
/// Pictures kept for one meeting, including those taken out of its notes since
/// the application started.
const MAX_PICTURES: usize = 50;
/// Bytes in one picture.
pub const MAX_PICTURE_BYTES: usize = 10 * 1024 * 1024;

/// A picture as it was added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotePicture {
    pub media_type: String,
    pub data: Vec<u8>,
}

fn check_bounds(blocks: &[NoteBlock]) -> Result<()> {
    if blocks.len() > MAX_BLOCKS {
        return Err(invalid("These notes have too many separate parts."));
    }
    let characters: usize = blocks
        .iter()
        .map(|block| match block {
            NoteBlock::Text { text } => text.chars().count(),
            NoteBlock::Picture { .. } => 0,
        })
        .sum();
    if characters > MAX_TEXT {
        return Err(invalid(
            "These notes are too long. A meeting can have up to 200,000 characters.",
        ));
    }
    Ok(())
}

fn check_picture(db: &Connection, meeting_id: &str, id: &str) -> R<()> {
    db.prepare_cached("SELECT 1 FROM note_pictures WHERE id = ?1 AND meeting_id = ?2")?
        .query_row((id, meeting_id), |_| Ok(()))
        .optional()?
        .ok_or_else(|| {
            invalid("A picture in these notes is no longer available.")
                .with_action("Remove it and add it again.")
                .into()
        })
}

/// The first piece of the notes that matches, as one line.
pub(crate) fn first_match(db: &Connection, meeting_id: &str, needle: &str) -> R<Option<String>> {
    let text = db
        .prepare_cached(
            "SELECT text FROM note_blocks WHERE meeting_id = ?1 AND instr(text_search, ?2) > 0
             ORDER BY position LIMIT 1",
        )?
        .query_row((meeting_id, needle), |r| r.get::<_, String>(0))
        .optional()?;
    Ok(text.map(|t| {
        let line = t.split_whitespace().collect::<Vec<_>>().join(" ");
        excerpt(&line, needle)
    }))
}

impl Store {
    pub fn notes(&self, meeting_id: &str) -> Result<MeetingNotes> {
        self.0.read(|db| {
            meetings::load(db, meeting_id)?;
            let mut statement = db.prepare_cached(
                "SELECT b.text, p.id, p.width, p.height
                 FROM note_blocks b LEFT JOIN note_pictures p ON p.id = b.picture_id
                 WHERE b.meeting_id = ?1 ORDER BY b.position",
            )?;
            let rows = statement.query_map([meeting_id], |r| {
                Ok(match r.get(0)? {
                    Some(text) => NoteBlock::Text { text },
                    None => NoteBlock::Picture {
                        id: r.get(1)?,
                        width: r.get(2)?,
                        height: r.get(3)?,
                    },
                })
            })?;
            Ok(MeetingNotes {
                meeting_id: meeting_id.to_owned(),
                blocks: rows.collect::<rusqlite::Result<_>>()?,
            })
        })
    }

    /// Replaces all notes of a meeting. Blank text is left out. Pictures that
    /// are no longer named stay for now, so that an editor can undo.
    pub fn save_notes(&self, meeting_id: &str, blocks: &[NoteBlock]) -> Result<()> {
        check_bounds(blocks)?;
        self.0.write(|tx| {
            meetings::load(tx, meeting_id)?;
            tx.execute(
                "DELETE FROM note_blocks WHERE meeting_id = ?1",
                [meeting_id],
            )?;
            let mut insert = tx.prepare_cached(
                "INSERT INTO note_blocks (meeting_id, position, text, text_search, picture_id)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (position, block) in blocks.iter().enumerate() {
                match block {
                    NoteBlock::Text { text } if text.trim().is_empty() => {}
                    NoteBlock::Text { text } => {
                        insert.execute((meeting_id, position, text, fold(text), None::<&str>))?;
                    }
                    // Its size comes from the stored picture.
                    NoteBlock::Picture { id, .. } => {
                        check_picture(tx, meeting_id, id)?;
                        let none = None::<&str>;
                        insert.execute((meeting_id, position, none, none, id))?;
                    }
                }
            }
            Ok(())
        })
    }

    /// Keeps a picture for the notes of a meeting. It becomes part of them
    /// when they are saved with the block this returns.
    pub fn add_note_picture(&self, meeting_id: &str, data: &[u8]) -> Result<NoteBlock> {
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
            meetings::load(tx, meeting_id)?;
            let kept: usize = tx.query_row(
                "SELECT count(*) FROM note_pictures WHERE meeting_id = ?1",
                [meeting_id],
                |r| r.get(0),
            )?;
            if kept >= MAX_PICTURES {
                return Err(invalid("A meeting can have up to 50 pictures.")
                    .with_action(
                        "Remove some, then quit Meeting Desk and open it again to make room.",
                    )
                    .into());
            }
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
        Ok(NoteBlock::Picture {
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

    /// Removes pictures that no notes name. Only for when the store opens: no
    /// editor is open then that could bring one back.
    pub(crate) fn remove_unused_pictures(&self) -> Result<()> {
        let removed = self.0.write(|tx| {
            Ok(tx.execute(
                "DELETE FROM note_pictures WHERE NOT EXISTS
                     (SELECT 1 FROM note_blocks b WHERE b.picture_id = note_pictures.id)",
                [],
            )?)
        })?;
        if removed > 0 {
            self.0.truncate_wal()?;
        }
        Ok(())
    }
}
