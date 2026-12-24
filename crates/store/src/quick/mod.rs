//! Notes that belong to no meeting until a person adds them to one. The same
//! documents as a meeting's notes, with a history of their own.

mod desk;
mod versions;

use crate::db::to_json;
use crate::error::{changed_since, R};
use crate::meetings::{self, found};
use crate::notes::document::{self, Document};
use crate::notes::place::QUICK;
use crate::notes::{self, files, NotePicture, SavedNoteFile};
use crate::search::{excerpt, fold, needle, one_line, opening};
use crate::store::now_ms;
use crate::Store;
use md_types::{AppError, NoteFile, QuickNote, QuickNoteInfo, QuickNoteSaved, Result};
use rusqlite::{Connection, Row};
use serde_json::Value;
use uuid::Uuid;

/// Characters of a title.
const MAX_TITLE: usize = 80;

/// A meeting in the Trash is not named; the link is there again when it is
/// restored.
const INFO: &str = "id, title, updated_at_ms,
    (SELECT m.id FROM meetings m WHERE m.id = meeting_id AND m.trashed_at_ms IS NULL)";

fn info(r: &Row) -> rusqlite::Result<QuickNoteInfo> {
    Ok(QuickNoteInfo {
        id: r.get(0)?,
        title: r.get(1)?,
        updated_at_ms: r.get(2)?,
        meeting_id: r.get(3)?,
        excerpt: None,
    })
}

/// A note as it is saved.
struct Kept {
    info: QuickNoteInfo,
    revision: u32,
    created_at_ms: i64,
    doc: Option<String>,
}

fn load(db: &Connection, id: &str) -> R<Kept> {
    let sql = format!(
        "SELECT {INFO}, revision, created_at_ms, doc FROM quick_notes
         WHERE id = ?1 AND deleted_at_ms IS NULL"
    );
    Ok(db.prepare_cached(&sql)?.query_row([id], |r| {
        Ok(Kept {
            info: info(r)?,
            revision: r.get(4)?,
            created_at_ms: r.get(5)?,
            doc: r.get(6)?,
        })
    })?)
}

impl Kept {
    fn saved(self) -> QuickNoteSaved {
        QuickNoteSaved {
            info: self.info,
            revision: self.revision,
        }
    }
}

fn parsed(doc: &str) -> Result<Value> {
    // serde's message may quote the content, so it is dropped.
    serde_json::from_str(doc).map_err(|_| AppError::internal("This note could not be read."))
}

fn note(db: &Connection, id: &str) -> R<QuickNote> {
    let kept = load(db, id)?;
    Ok(QuickNote {
        doc: kept.doc.as_deref().map(parsed).transpose()?,
        info: kept.info,
        revision: kept.revision,
    })
}

/// The first line with text.
fn title(document: &Document) -> String {
    let mut lines = document.runs.iter().flat_map(|run| run.lines());
    let line = lines.find(|l| !l.trim().is_empty()).unwrap_or_default();
    opening(&one_line(line), MAX_TITLE)
}

fn write(db: &Connection, id: &str, document: &Document) -> R<()> {
    let doc = (!document.blank).then_some(&document.json);
    let rows = db.execute(
        "UPDATE quick_notes
         SET title = ?2, doc = ?3, updated_at_ms = ?4, revision = revision + 1
         WHERE id = ?1 AND deleted_at_ms IS NULL",
        (id, title(document), doc, now_ms()),
    )?;
    found(rows)?;
    notes::write_texts(db, &QUICK, id, &document.runs)
}

/// The line that matches. Only a match across lines shows several.
fn matching_line(db: &Connection, id: &str, needle: &str) -> R<Option<String>> {
    let text = notes::matching(db, &QUICK, id, needle)?;
    Ok(text.map(|text| {
        let line = text.lines().find(|l| fold(l).contains(needle));
        excerpt(&one_line(line.unwrap_or(&text)), needle)
    }))
}

impl Store {
    /// Last changed first. Blank query text matches everything.
    pub fn quick_notes(&self, query: Option<&str>) -> Result<Vec<QuickNoteInfo>> {
        let needle = needle(query);
        let sql = format!(
            "SELECT {INFO} FROM quick_notes n
             WHERE deleted_at_ms IS NULL AND (?1 IS NULL OR EXISTS
                 (SELECT 1 FROM quick_note_texts t
                  WHERE t.note_id = n.id AND instr(t.text_search, ?1) > 0))
             ORDER BY updated_at_ms DESC, rowid DESC"
        );
        self.0.read(|db| {
            let mut found = db
                .prepare_cached(&sql)?
                .query_map([&needle], info)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if let Some(needle) = &needle {
                for note in &mut found {
                    note.excerpt = matching_line(db, &note.id, needle)?;
                }
            }
            Ok(found)
        })
    }

    /// Those added to a meeting, last changed first.
    pub fn quick_notes_of(&self, meeting_id: &str) -> Result<Vec<QuickNoteInfo>> {
        let sql = format!(
            "SELECT {INFO} FROM quick_notes WHERE meeting_id = ?1 AND deleted_at_ms IS NULL
             ORDER BY updated_at_ms DESC, rowid DESC"
        );
        self.0.read(|db| {
            let mut statement = db.prepare_cached(&sql)?;
            let rows = statement.query_map([meeting_id], info)?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    pub fn quick_note(&self, id: &str) -> Result<QuickNote> {
        self.0.read(|db| note(db, id))
    }

    /// Markdown of each of its text blocks.
    pub fn quick_note_blocks(&self, id: &str) -> Result<Vec<String>> {
        let doc = self.quick_note(id)?.doc;
        Ok(doc
            .as_ref()
            .map(notes::markdown::blocks)
            .unwrap_or_default())
    }

    /// Returns the id of an empty note.
    pub fn new_quick_note(&self) -> Result<String> {
        let id = Uuid::new_v4().to_string();
        self.0.write(|tx| {
            tx.execute(
                "INSERT INTO quick_notes (id, title, revision, created_at_ms, updated_at_ms)
                 VALUES (?1, '', 0, ?2, ?2)",
                (&id, now_ms()),
            )?;
            Ok(())
        })?;
        Ok(id)
    }

    /// Replaces the document of a note, by the same rules as a meeting's notes.
    /// Refused unless `base` is the present revision. `keep` puts the state
    /// before into the history whatever its age, as before a transform.
    pub fn save_quick_note(
        &self,
        id: &str,
        doc: &Value,
        base: u32,
        keep: bool,
    ) -> Result<QuickNoteSaved> {
        let document = document::check_or_none(doc)?;
        self.0.write(|tx| {
            let now = load(tx, id)?;
            if now.revision != base {
                return Err(changed_since().into());
            }
            if now.doc.as_ref() == (!document.blank).then_some(&document.json) {
                return Ok(now.saved());
            }
            files::check_exist(tx, &QUICK, id, &document)?;
            if keep || versions::is_due(tx, &now, &document)? {
                versions::keep(tx, &now)?;
            }
            write(tx, id, &document)?;
            Ok(load(tx, id)?.saved())
        })
    }

    /// Hides a note until the store next opens, which removes it for good.
    pub fn delete_quick_note(&self, id: &str) -> Result<()> {
        let sql =
            "UPDATE quick_notes SET deleted_at_ms = coalesce(deleted_at_ms, ?2) WHERE id = ?1";
        self.0.write(|tx| found(tx.execute(sql, (id, now_ms()))?))
    }

    pub fn restore_quick_note(&self, id: &str) -> Result<()> {
        let sql = "UPDATE quick_notes SET deleted_at_ms = NULL WHERE id = ?1";
        self.0.write(|tx| found(tx.execute(sql, [id])?))
    }

    /// Adds a note to a meeting, or with None takes it away from its meeting.
    pub fn attach_quick_note(&self, id: &str, meeting_id: Option<&str>) -> Result<()> {
        let sql = "UPDATE quick_notes SET meeting_id = ?2 WHERE id = ?1 AND deleted_at_ms IS NULL";
        self.0.write(|tx| {
            if let Some(meeting) = meeting_id {
                meetings::load(tx, meeting)?;
            }
            found(tx.execute(sql, (id, meeting_id))?)
        })
    }

    pub fn add_quick_note_picture(&self, id: &str, data: &[u8]) -> Result<NoteFile> {
        self.add_picture_to(&QUICK, id, data)
    }

    pub fn quick_note_picture(&self, id: &str, picture: &str) -> Result<NotePicture> {
        self.picture_of(&QUICK, id, picture)
    }

    pub fn add_quick_note_file(&self, id: &str, name: &str, data: Vec<u8>) -> Result<NoteFile> {
        self.add_file_to(&QUICK, id, name, data)
    }

    pub fn quick_note_file(&self, id: &str, file: &str) -> Result<SavedNoteFile> {
        self.file_of(&QUICK, id, file)
    }

    pub fn quick_note_file_name(&self, id: &str, file: &str) -> Result<String> {
        self.file_name_of(&QUICK, id, file)
    }

    /// Removes deleted notes for good, and empty ones that a crash left
    /// behind. Only for when the store opens: nobody can undo any more.
    pub(crate) fn remove_deleted_quick_notes(&self) -> Result<()> {
        let removed = self.0.write(|tx| {
            let open = to_json(&desk::load(tx)?.open)?;
            Ok(tx.execute(
                "DELETE FROM quick_notes WHERE deleted_at_ms IS NOT NULL OR
                     (doc IS NULL AND id NOT IN (SELECT value FROM json_each(?1))
                      AND NOT EXISTS (SELECT 1 FROM quick_note_versions v WHERE v.note_id = id))",
                [open],
            )?)
        })?;
        if removed > 0 {
            self.0.truncate_wal()?;
        }
        Ok(())
    }
}
