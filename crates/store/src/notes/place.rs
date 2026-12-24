//! Whose notes they are. The rules are the same for a meeting and for a quick
//! note; only the tables differ.

use crate::error::{not_found, R};
use crate::meetings;
use rusqlite::Connection;

pub(crate) struct Place {
    /// The column that names the owner in the tables below.
    pub owner: &'static str,
    pub texts: &'static str,
    pub pictures: &'static str,
    pub files: &'static str,
    /// Where documents may name a picture or file: table and owner's column.
    pub documents: &'static [(&'static str, &'static str)],
    /// Fails when the owner is gone.
    pub exists: fn(&Connection, &str) -> R<()>,
    /// The owner at the start of a sentence, and how to make room there.
    pub called: &'static str,
    pub make_room: &'static str,
}

pub(crate) static MEETING: Place = Place {
    owner: "meeting_id",
    texts: "note_texts",
    pictures: "note_pictures",
    files: "note_files",
    documents: &[("notes", "meeting_id")],
    exists: |db, id| meetings::load(db, id).map(|_| ()),
    called: "A meeting",
    make_room: "Remove some, then quit Meeting Desk and open it again to make room.",
};

pub(crate) static QUICK: Place = Place {
    owner: "note_id",
    texts: "quick_note_texts",
    pictures: "quick_note_pictures",
    files: "quick_note_files",
    documents: &[("quick_notes", "id"), ("quick_note_versions", "note_id")],
    exists: |db, id| {
        let sql = "SELECT 1 FROM quick_notes WHERE id = ?1 AND deleted_at_ms IS NULL";
        if db.prepare_cached(sql)?.exists([id])? {
            Ok(())
        } else {
            Err(not_found().into())
        }
    },
    called: "A note",
    // The history still names those taken out, so removing some may not help.
    make_room: "Use a new note for more.",
};
