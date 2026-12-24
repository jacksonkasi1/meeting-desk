//! Renaming and moving many meetings at once.

use crate::error::{invalid, R};
use crate::folders::{clean, insert, opening};
use crate::meetings::{clean_name, set_title, TitleSource};
use crate::Store;
use md_types::{LibraryPlan, Result, Summary};
use rusqlite::{Connection, OptionalExtension};
use std::collections::HashSet;

/// Changes one plan may hold.
const MAX_CHANGES: usize = 1000;

/// What can be said about a meeting in one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryEntry {
    pub meeting_id: String,
    pub title: String,
    pub folder: Option<String>,
    pub created_at_ms: i64,
    /// From its summary, or else the first words said. May be empty.
    pub about: String,
}

fn folder_named(db: &Connection, name: &str) -> R<String> {
    let (name, key) = clean(name)?;
    let existing = db
        .query_row("SELECT id FROM folders WHERE name_key = ?1", [&key], |r| {
            r.get(0)
        })
        .optional()?;
    match existing {
        Some(id) => Ok(id),
        None => insert(db, &name, &key),
    }
}

/// Whether two names mean the same folder.
fn same_folder(a: &str, b: &str) -> bool {
    clean(a).is_ok_and(|a| clean(b).is_ok_and(|b| a.1 == b.1))
}

impl Store {
    /// The newest meetings, at most `limit`.
    pub fn library_entries(&self, limit: usize) -> Result<Vec<LibraryEntry>> {
        self.0.read(|db| {
            let mut statement = db.prepare_cached(
                "SELECT m.id, m.title, f.name, m.created_at_ms, s.content
                 FROM meetings m LEFT JOIN folders f ON f.id = m.folder_id
                                 LEFT JOIN summaries s ON s.meeting_id = m.id
                 ORDER BY m.created_at_ms DESC, m.rowid DESC LIMIT ?1",
            )?;
            let rows = statement.query_map([limit], |r| {
                let summary: Option<String> = r.get(4)?;
                Ok(LibraryEntry {
                    meeting_id: r.get(0)?,
                    title: r.get(1)?,
                    folder: r.get(2)?,
                    created_at_ms: r.get(3)?,
                    about: summary
                        .and_then(|s| serde_json::from_str::<Summary>(&s).ok())
                        .map(|s| s.overview)
                        .unwrap_or_default(),
                })
            })?;
            let mut entries = rows.collect::<rusqlite::Result<Vec<_>>>()?;
            for entry in entries.iter_mut().filter(|e| e.about.is_empty()) {
                entry.about = opening(db, &entry.meeting_id)?;
            }
            Ok(entries)
        })
    }

    /// Leaves out what would change nothing, so a person sees only real
    /// changes, and gives existing folders their own spelling.
    pub fn trim_plan(&self, plan: LibraryPlan) -> Result<LibraryPlan> {
        let folders = self.folders()?;
        let mut changes = plan.changes;
        for change in &mut changes {
            change.new_title.take_if(|t| *t == change.current_title);
            let current = change.current_folder.as_deref();
            change
                .new_folder
                .take_if(|f| current.is_some_and(|c| same_folder(c, f)));
            if let Some(name) = &mut change.new_folder {
                if let Some(folder) = folders.iter().find(|f| same_folder(&f.name, name)) {
                    name.clone_from(&folder.name);
                }
            }
        }
        changes.retain(|c| c.new_title.is_some() || c.new_folder.is_some());
        Ok(LibraryPlan { changes })
    }

    /// Makes every change of a plan a person agreed to, or none of them.
    /// Missing folders are made. Meetings deleted in the meantime are skipped.
    pub fn apply_library_plan(&self, plan: &LibraryPlan) -> Result<()> {
        if plan.changes.len() > MAX_CHANGES {
            return Err(invalid("That is too many changes at once."));
        }
        let mut seen = HashSet::new();
        if !plan.changes.iter().all(|c| seen.insert(&c.meeting_id)) {
            return Err(invalid("A meeting is in these changes twice."));
        }
        self.0.write(|tx| {
            for change in &plan.changes {
                let title = change.new_title.as_deref().map(clean_name).transpose()?;
                if let Some(folder) = &change.new_folder {
                    clean(folder)?;
                }
                let now: Option<String> = tx
                    .query_row(
                        "SELECT title FROM meetings WHERE id = ?1",
                        [&change.meeting_id],
                        |r| r.get(0),
                    )
                    .optional()?;
                let Some(now) = now else { continue };
                if let Some(title) = title {
                    if title.chars().any(char::is_control) {
                        return Err(invalid("That name cannot be used.").into());
                    }
                    if title != now {
                        set_title(tx, &change.meeting_id, title, TitleSource::Person)?;
                    }
                }
                if let Some(folder) = &change.new_folder {
                    let folder = folder_named(tx, folder)?;
                    tx.execute(
                        "UPDATE meetings SET folder_id = ?2 WHERE id = ?1",
                        (&change.meeting_id, folder),
                    )?;
                }
            }
            Ok(())
        })
    }
}
