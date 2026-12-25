//! Folders the user sorts meetings into, and what can be told about a
//! meeting without opening it.

use crate::db::{name_of, named};
use crate::error::{disposed, invalid, state, R};
use crate::meetings::{found, load};
use crate::search::fold;
use crate::store::now_ms;
use crate::Store;
use md_types::{ErrorCode, Folder, FolderColor, FolderIcon, Meeting, MeetingOverview, Result};
use rusqlite::{Connection, OptionalExtension, Statement};
use std::path::PathBuf;
use uuid::Uuid;

const MAX_FOLDER_NAME: usize = 80;
/// Characters of transcript or summary in an overview.
const OPENING: usize = 300;

/// Without those in the Trash.
const COLUMNS: &str = "f.id, f.name,
    (SELECT count(*) FROM meetings m WHERE m.folder_id = f.id AND m.trashed_at_ms IS NULL),
    f.icon, f.color";

fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Folder> {
    Ok(Folder {
        id: r.get(0)?,
        name: r.get(1)?,
        meeting_count: r.get(2)?,
        icon: named(r, 3)?,
        color: named(r, 4)?,
    })
}

/// The name as shown, and the form that must be unique.
pub(crate) fn clean(name: &str) -> Result<(String, String)> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let key = fold(&name);
    if key.is_empty() || name.chars().any(char::is_control) {
        return Err(invalid("Enter a folder name."));
    }
    if name.chars().count() > MAX_FOLDER_NAME {
        return Err(invalid("Enter a folder name of up to 80 characters."));
    }
    Ok((name, key))
}

pub(crate) fn check_unused(db: &Connection, key: &str, except: &str) -> R<()> {
    let sql = "SELECT 1 FROM folders WHERE name_key = ?1 AND id <> ?2";
    let taken = db
        .query_row(sql, (key, except), |_| Ok(()))
        .optional()?
        .is_some();
    if taken {
        return Err(state("There is already a folder with that name.").into());
    }
    Ok(())
}

/// Returns the new folder's id.
pub(crate) fn insert(db: &Connection, name: &str, key: &str) -> R<String> {
    let id = Uuid::new_v4().to_string();
    db.execute(
        "INSERT INTO folders (id, name, name_key, created_at_ms) VALUES (?1, ?2, ?3, ?4)",
        (&id, name, key, now_ms()),
    )?;
    Ok(id)
}

pub(crate) fn exists(db: &Connection, id: &str) -> R<bool> {
    let sql = "SELECT EXISTS (SELECT 1 FROM folders WHERE id = ?1)";
    Ok(db.query_row(sql, [id], |r| r.get(0))?)
}

pub(crate) fn rename(db: &Connection, id: &str, name: &str) -> R<()> {
    let (name, key) = clean(name)?;
    check_unused(db, &key, id)?;
    let sql = "UPDATE folders SET name = ?2, name_key = ?3 WHERE id = ?1";
    found(db.execute(sql, (id, name, key))?)
}

/// Its meetings stay, without a folder.
pub(crate) fn delete(db: &Connection, id: &str) -> R<()> {
    found(db.execute("DELETE FROM folders WHERE id = ?1", [id])?)
}

impl Store {
    /// In alphabetical order.
    pub fn folders(&self) -> Result<Vec<Folder>> {
        self.0.read(|db| {
            let sql = format!("SELECT {COLUMNS} FROM folders f ORDER BY f.name_key");
            let mut statement = db.prepare_cached(&sql)?;
            let rows = statement.query_map([], from_row)?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    pub fn create_folder(&self, name: &str) -> Result<Folder> {
        let (name, key) = clean(name)?;
        let id = self.0.write(|tx| {
            check_unused(tx, &key, "")?;
            insert(tx, &name, &key)
        })?;
        Ok(Folder {
            id,
            name,
            meeting_count: 0,
            icon: FolderIcon::default(),
            color: FolderColor::default(),
        })
    }

    pub fn rename_folder(&self, id: &str, name: &str) -> Result<()> {
        self.0.write(|tx| rename(tx, id, name))
    }

    pub fn set_folder_look(&self, id: &str, icon: FolderIcon, color: FolderColor) -> Result<()> {
        let sql = "UPDATE folders SET icon = ?2, color = ?3 WHERE id = ?1";
        self.0
            .write(|tx| found(tx.execute(sql, (id, name_of(&icon), name_of(&color)))?))
    }

    /// Its meetings stay, without a folder.
    pub fn delete_folder(&self, id: &str) -> Result<()> {
        self.0.write(|tx| delete(tx, id))
    }

    pub fn set_meeting_folder(&self, meeting_id: &str, folder_id: Option<&str>) -> Result<Meeting> {
        self.0.write(|tx| {
            if let Some(folder) = folder_id {
                // Reported as gone, not as a failed constraint.
                tx.query_row("SELECT 1 FROM folders WHERE id = ?1", [folder], |_| Ok(()))?;
            }
            let sql = "UPDATE meetings SET folder_id = ?2 WHERE id = ?1";
            found(tx.execute(sql, (meeting_id, folder_id))?)?;
            load(tx, meeting_id)
        })
    }

    pub fn meeting_overview(&self, meeting_id: &str) -> Result<MeetingOverview> {
        let (speakers, opening, recorded) = self.0.read(|db| {
            load(db, meeting_id)?;
            let speakers = db
                .prepare_cached(
                    "SELECT s.name FROM speakers s
                     WHERE s.meeting_id = ?1 AND s.merged_into IS NULL
                       AND EXISTS (SELECT 1 FROM transcript_segments g WHERE g.speaker_id = s.id)
                     ORDER BY s.color",
                )?
                .query_map([meeting_id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            let bytes = db.query_row(
                "SELECT coalesce(sum(bytes), 0) FROM audio_chunks WHERE meeting_id = ?1",
                [meeting_id],
                |r| r.get(0),
            )?;
            Ok((speakers, opening(db, meeting_id)?, bytes))
        })?;
        let told = beginning(&self.summary_blocks(meeting_id)?);
        let (audio_path, audio_bytes) = match self.audio_folder(meeting_id) {
            Ok(path) => (path.into_os_string().into_string().ok(), recorded),
            // Still on the drive that is not connected.
            Err(e) if e.code == ErrorCode::StorageUnavailable => (None, recorded),
            Err(e) if e.code == ErrorCode::AudioDisposed => (None, 0),
            Err(e) => return Err(e),
        };
        Ok(MeetingOverview {
            meeting_id: meeting_id.to_owned(),
            speakers,
            summarised: !told.is_empty(),
            opening: if told.is_empty() { opening } else { told },
            audio_bytes,
            audio_available: audio_path.is_some(),
            audio_path,
        })
    }

    /// Where this meeting's encrypted audio is.
    pub fn audio_folder(&self, meeting_id: &str) -> Result<PathBuf> {
        if !self.audio_available(meeting_id)? {
            return Err(disposed());
        }
        let root: Option<String> = self.0.read(|db| {
            let sql = "SELECT audio_root FROM meetings WHERE id = ?1 AND trashed_at_ms IS NULL";
            Ok(db.query_row(sql, [meeting_id], |r| r.get(0))?)
        })?;
        Ok(self.audio_root(root.as_deref()).join(meeting_id))
    }
}

/// What a summary says before its first heading, as plain words.
fn beginning(blocks: &[String]) -> String {
    let words: Vec<String> = blocks
        .iter()
        .take_while(|block| !block.starts_with('#'))
        .map(|block| block.replace("**", ""))
        .collect();
    crate::search::opening(words.join(" ").trim(), OPENING)
}

/// The first words said, cut between words.
pub(crate) fn opening(db: &Connection, meeting_id: &str) -> R<String> {
    opening_with(&mut opening_query(db)?, meeting_id)
}

/// For asking about many meetings: prepared once, it answers each of them in
/// a fraction of the time a statement taken from the cache needs.
pub(crate) fn opening_query(db: &Connection) -> R<Statement<'_>> {
    Ok(db.prepare(
        "SELECT text FROM transcript_segments WHERE meeting_id = ?1 ORDER BY start_ms, position",
    )?)
}

pub(crate) fn opening_with(statement: &mut Statement<'_>, meeting_id: &str) -> R<String> {
    let mut rows = statement.query([meeting_id])?;
    let mut out = String::new();
    let mut length = 0;
    while let Some(row) = rows.next()? {
        for word in row.get_ref(0)?.as_str().unwrap_or("").split_whitespace() {
            let more = word.chars().count() + usize::from(length > 0);
            if length + more > OPENING {
                if out.is_empty() {
                    out.extend(word.chars().take(OPENING));
                }
                out.push('…');
                return Ok(out);
            }
            if length > 0 {
                out.push(' ');
            }
            out.push_str(word);
            length += more;
        }
    }
    Ok(out)
}
