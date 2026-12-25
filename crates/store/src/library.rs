//! Renaming and moving many meetings at once.

use crate::error::{changed_since, invalid, R};
use crate::folders::{self, clean, insert, opening_query, opening_with};
use crate::meetings::{clean_name, set_title, TitleSource};
use crate::search::fold;
use crate::{summaries, Store};
use md_types::{AssistantScope, LibraryPlan, Result};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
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

/// What a plan replaced, for undoing it.
#[derive(Serialize, Deserialize)]
pub(crate) struct PlanUndo {
    moved: Vec<Moved>,
    /// Folders that did not exist before, by id and name.
    made: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize)]
struct Moved {
    meeting_id: String,
    title: Option<Replaced<Title>>,
    folder: Option<Replaced<Option<String>>>,
}

#[derive(Serialize, Deserialize)]
struct Replaced<T> {
    before: T,
    after: T,
}

#[derive(Serialize, Deserialize, PartialEq)]
struct Title {
    text: String,
    source: String,
}

struct Placed {
    title: Title,
    folder: Option<(String, String)>,
}

fn place(db: &Connection, meeting_id: &str) -> R<Option<Placed>> {
    Ok(db
        .prepare_cached(
            "SELECT m.title, m.title_source, f.id, f.name
             FROM meetings m LEFT JOIN folders f ON f.id = m.folder_id
             WHERE m.id = ?1 AND m.trashed_at_ms IS NULL",
        )?
        .query_row([meeting_id], |r| {
            Ok(Placed {
                title: Title {
                    text: r.get(0)?,
                    source: r.get(1)?,
                },
                folder: r.get::<_, Option<String>>(2)?.zip(r.get(3)?),
            })
        })
        .optional()?)
}

/// Whether two names mean the same folder.
fn same_folder(a: &str, b: &str) -> bool {
    clean(a).is_ok_and(|a| clean(b).is_ok_and(|b| a.1 == b.1))
}

pub(crate) fn check_plan(plan: &LibraryPlan) -> Result<()> {
    if plan.changes.len() > MAX_CHANGES {
        return Err(invalid("That is too many changes at once."));
    }
    let mut seen = HashSet::new();
    if !plan.changes.iter().all(|c| seen.insert(&c.meeting_id)) {
        return Err(invalid("A meeting is in these changes twice."));
    }
    for change in &plan.changes {
        if let Some(title) = &change.new_title {
            if clean_name(title)?.chars().any(char::is_control) {
                return Err(invalid("That name cannot be used."));
            }
        }
        if let Some(folder) = &change.new_folder {
            clean(folder)?;
        }
    }
    Ok(())
}

/// Makes every change of a plan. Fails when what it replaces is no longer as
/// the plan says. Missing folders are made, and meetings that were deleted are
/// skipped.
pub(crate) fn apply_plan(db: &Connection, plan: &LibraryPlan) -> R<PlanUndo> {
    check_plan(plan)?;
    let mut undo = PlanUndo {
        moved: vec![],
        made: vec![],
    };
    for change in &plan.changes {
        let id = &change.meeting_id;
        let Some(now) = place(db, id)? else { continue };
        let title = match &change.new_title {
            Some(_) if now.title.text != change.current_title => return Err(changed_since().into()),
            Some(new) if clean_name(new)? != now.title.text => {
                set_title(db, id, clean_name(new)?, TitleSource::Person)?;
                let after = place(db, id)?.ok_or_else(changed_since)?.title;
                Some(Replaced {
                    before: now.title,
                    after,
                })
            }
            _ => None,
        };
        let folder = match &change.new_folder {
            Some(name) => {
                let as_planned = match (&now.folder, &change.current_folder) {
                    (Some((_, a)), Some(b)) => same_folder(a, b),
                    (None, None) => true,
                    _ => false,
                };
                if !as_planned {
                    return Err(changed_since().into());
                }
                let (name, key) = clean(name)?;
                let existing = db
                    .query_row("SELECT id FROM folders WHERE name_key = ?1", [&key], |r| {
                        r.get(0)
                    })
                    .optional()?;
                let target = match existing {
                    Some(id) => id,
                    None => {
                        let made: String = insert(db, &name, &key)?;
                        undo.made.push((made.clone(), name));
                        made
                    }
                };
                move_to(db, id, Some(&target))?;
                Some(Replaced {
                    before: now.folder.map(|f| f.0),
                    after: Some(target),
                })
            }
            None => None,
        };
        undo.moved.push(Moved {
            meeting_id: id.clone(),
            title,
            folder,
        });
    }
    Ok(undo)
}

fn move_to(db: &Connection, meeting_id: &str, folder: Option<&str>) -> R<()> {
    db.execute(
        "UPDATE meetings SET folder_id = ?2 WHERE id = ?1",
        (meeting_id, folder),
    )?;
    Ok(())
}

/// Puts everything back, or nothing when any of it was changed since.
pub(crate) fn undo_plan(db: &Connection, undo: &PlanUndo) -> R<()> {
    for moved in &undo.moved {
        let id = &moved.meeting_id;
        let now = place(db, id)?.ok_or_else(changed_since)?;
        if let Some(title) = &moved.title {
            if now.title != title.after {
                return Err(changed_since().into());
            }
            let before = &title.before;
            db.execute(
                "UPDATE meetings SET title = ?2, title_search = ?3, title_source = ?4 WHERE id = ?1",
                (id, &before.text, fold(&before.text), &before.source),
            )?;
        }
        if let Some(folder) = &moved.folder {
            if now.folder.map(|f| f.0) != folder.after {
                return Err(changed_since().into());
            }
            if let Some(before) = &folder.before {
                if !folders::exists(db, before)? {
                    return Err(changed_since().into());
                }
            }
            move_to(db, id, folder.before.as_deref())?;
        }
    }
    // One that a person has used or renamed since is theirs now.
    for (id, name) in &undo.made {
        db.execute(
            "DELETE FROM folders WHERE id = ?1 AND name = ?2
             AND NOT EXISTS (SELECT 1 FROM meetings WHERE folder_id = ?1)",
            (id, name),
        )?;
    }
    Ok(())
}

/// `filter` may use ?1, which is `value`.
fn entries(
    db: &Connection,
    filter: &str,
    value: Option<&str>,
    limit: usize,
) -> R<Vec<LibraryEntry>> {
    let mut statement = db.prepare_cached(&format!(
        "SELECT m.id, m.title, f.name, m.created_at_ms, s.content, s.doc
         FROM meetings m LEFT JOIN folders f ON f.id = m.folder_id
                         LEFT JOIN summaries s ON s.meeting_id = m.id
         WHERE m.trashed_at_ms IS NULL AND (?1 IS NULL OR {filter})
         ORDER BY m.created_at_ms DESC, m.rowid DESC LIMIT ?2"
    ))?;
    let rows = statement.query_map((value, limit), |r| {
        let (written, doc): (Option<String>, Option<String>) = (r.get(4)?, r.get(5)?);
        Ok(LibraryEntry {
            meeting_id: r.get(0)?,
            title: r.get(1)?,
            folder: r.get(2)?,
            created_at_ms: r.get(3)?,
            about: written
                .and_then(|w| summaries::about(&w, doc.as_deref()))
                .unwrap_or_default(),
        })
    })?;
    let mut entries = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut said = opening_query(db)?;
    for entry in entries.iter_mut().filter(|e| e.about.is_empty()) {
        entry.about = opening_with(&mut said, &entry.meeting_id)?;
    }
    Ok(entries)
}

impl Store {
    /// The newest meetings, at most `limit`.
    pub fn library_entries(&self, limit: usize) -> Result<Vec<LibraryEntry>> {
        self.0.read(|db| entries(db, "1", None, limit))
    }

    /// The meetings a question may reach, newest first. Those deleted since
    /// are left out.
    pub fn meetings_in(&self, scope: &AssistantScope) -> Result<Vec<LibraryEntry>> {
        let all = i64::MAX as usize;
        self.0.read(|db| match scope {
            AssistantScope::All => entries(db, "1", None, all),
            AssistantScope::Folder { id } => entries(db, "m.folder_id = ?1", Some(id), all),
            AssistantScope::Meetings { ids } => {
                let ids = crate::db::to_json(ids)?;
                let filter = "m.id IN (SELECT value FROM json_each(?1))";
                entries(db, filter, Some(&ids), all)
            }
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
    pub fn apply_library_plan(&self, plan: &LibraryPlan) -> Result<()> {
        self.0.write(|tx| apply_plan(tx, plan).map(|_| ()))
    }
}
