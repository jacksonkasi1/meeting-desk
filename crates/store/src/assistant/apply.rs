//! Makes a proposed change and takes it back. Both check first that nothing
//! newer would be overwritten.

use crate::db::{name_of, named};
use crate::error::{changed_since, invalid, state, R};
use crate::library::{apply_plan, undo_plan, PlanUndo};
use crate::search::fold;
use crate::summaries::{self, content, Kept};
use crate::transcript::load_segment;
use crate::{edits, folders};
use md_types::{
    FolderColor, FolderIcon, NotesUndo, ProposedChange, Segment, Summary, SummaryContent,
};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

const MAX_SUMMARY: usize = 200_000;
const MAX_ENTRIES: usize = 1000;

#[derive(Serialize, Deserialize)]
pub(super) enum Undo {
    Library(PlanUndo),
    CreatedFolder {
        id: String,
        name: String,
    },
    RenamedFolder {
        id: String,
        before: String,
        after: String,
    },
    DeletedFolder {
        id: String,
        name: String,
        created_at_ms: i64,
        meetings: Vec<String>,
        #[serde(default)]
        icon: FolderIcon,
        #[serde(default)]
        color: FolderColor,
    },
    Summary {
        meeting_id: String,
        before: Box<Summary>,
        after: Box<Summary>,
        /// The whole text around the change, when a person had edited it.
        #[serde(default)]
        docs: Option<(serde_json::Value, serde_json::Value)>,
    },
    Speaker {
        edit: Edit,
        speaker_id: String,
        before: String,
        after: String,
        renamed: bool,
    },
    Merge(Edit),
    Passage {
        edit: Edit,
        before: Box<Segment>,
        after: Box<Segment>,
    },
    Notes(NotesUndo),
}

/// One step of a transcript's own undo history.
#[derive(Serialize, Deserialize)]
pub(super) struct Edit {
    meeting_id: String,
    number: i64,
}

impl Edit {
    /// The step that was just made.
    fn latest(db: &Connection, meeting_id: &str) -> R<Self> {
        let number = edits::latest_edit(db, meeting_id)?.ok_or_else(nothing_new)?;
        Ok(Self {
            meeting_id: meeting_id.to_owned(),
            number,
        })
    }

    fn is_latest(&self, db: &Connection) -> R<bool> {
        Ok(edits::latest_edit(db, &self.meeting_id)? == Some(self.number))
    }

    fn undo(&self, db: &Connection) -> R<()> {
        edits::undo_latest(db, &self.meeting_id).map(|_| ())
    }
}

fn nothing_new() -> md_types::AppError {
    state("That is how it is already.")
}

fn same<T: PartialEq + ?Sized>(now: &T, proposed: &T) -> R<()> {
    if now == proposed {
        Ok(())
    } else {
        Err(changed_since().into())
    }
}

/// A missing row means it was deleted since.
fn or_changed<T>(row: rusqlite::Result<T>) -> R<T> {
    row.optional()?.ok_or_else(|| changed_since().into())
}

fn folder_name(db: &Connection, id: &str) -> R<String> {
    or_changed(db.query_row("SELECT name FROM folders WHERE id = ?1", [id], |r| r.get(0)))
}

/// The meeting, name and renamed flag of a speaker that is not merged away.
fn speaker(db: &Connection, id: &str) -> R<(String, String, bool)> {
    or_changed(db.query_row(
        "SELECT meeting_id, name, renamed FROM speakers WHERE id = ?1 AND merged_into IS NULL",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ))
}

fn passage(db: &Connection, id: &str) -> R<(String, Segment)> {
    match load_segment(db, id) {
        Err(crate::error::StoreError::Db(rusqlite::Error::QueryReturnedNoRows)) => {
            Err(changed_since().into())
        }
        other => other,
    }
}

/// The saved summary, unless a new one is on its way and would replace it.
fn summary(db: &Connection, meeting_id: &str) -> R<Kept> {
    let kept = summaries::load(db, meeting_id)?.ok_or_else(changed_since)?;
    let waiting: bool = db.query_row(
        "SELECT state = 'waiting' FROM summaries WHERE meeting_id = ?1",
        [meeting_id],
        |r| r.get(0),
    )?;
    if waiting {
        return Err(state("A new summary is being written. Try again after it.").into());
    }
    Ok(kept)
}

fn check_summary(new: &SummaryContent) -> R<()> {
    let texts = [&new.overview]
        .into_iter()
        .chain(&new.key_points)
        .chain(&new.decisions)
        .chain(new.actions.iter().map(|a| &a.text))
        .chain(new.actions.iter().filter_map(|a| a.owner.as_ref()));
    let (count, length) = texts.fold((0, 0), |(n, l), t| (n + 1, l + t.trim().chars().count()));
    if length == 0 {
        return Err(invalid("A summary cannot be empty.").into());
    }
    if count > MAX_ENTRIES || length > MAX_SUMMARY {
        return Err(invalid("This summary is too long.").into());
    }
    Ok(())
}

pub(super) fn apply(db: &Connection, what: &ProposedChange) -> R<Undo> {
    match what {
        ProposedChange::Library { plan } => Ok(Undo::Library(apply_plan(db, plan)?)),
        ProposedChange::CreateFolder { name } => {
            let (name, key) = folders::clean(name)?;
            folders::check_unused(db, &key, "")?;
            let id = folders::insert(db, &name, &key)?;
            Ok(Undo::CreatedFolder { id, name })
        }
        ProposedChange::RenameFolder {
            folder_id,
            current_name,
            new_name,
        } => {
            let before = folder_name(db, folder_id)?;
            same(&before, current_name)?;
            folders::rename(db, folder_id, new_name)?;
            Ok(Undo::RenamedFolder {
                id: folder_id.clone(),
                before,
                after: folder_name(db, folder_id)?,
            })
        }
        ProposedChange::DeleteFolder { folder_id, name } => delete_folder(db, folder_id, name),
        ProposedChange::Summary {
            meeting_id,
            before,
            after,
            ..
        } => {
            let now = summary(db, meeting_id)?;
            let old = now.summary(db, meeting_id)?;
            same(&content(&old), before)?;
            if before == after {
                return Err(nothing_new().into());
            }
            check_summary(after)?;
            let new = now.changed(after);
            summaries::save(db, meeting_id, &new)?;
            Ok(Undo::Summary {
                meeting_id: meeting_id.clone(),
                before: Box::new(now.written()),
                after: Box::new(new.written()),
                docs: now.doc.zip(new.doc),
            })
        }
        ProposedChange::Speaker {
            meeting_id,
            speaker_id,
            current_name,
            new_name,
            ..
        } => {
            let (meeting, before, renamed) = speaker(db, speaker_id)?;
            same(&meeting, meeting_id)?;
            same(&before, current_name)?;
            if new_name.trim() == before {
                return Err(nothing_new().into());
            }
            edits::name_speaker(db, speaker_id, new_name, true)?;
            Ok(Undo::Speaker {
                edit: Edit::latest(db, meeting_id)?,
                speaker_id: speaker_id.clone(),
                before,
                after: speaker(db, speaker_id)?.1,
                renamed,
            })
        }
        ProposedChange::MergeSpeakers {
            meeting_id,
            from_id,
            from_name,
            into_id,
            into_name,
            ..
        } => {
            for (id, name) in [(from_id, from_name), (into_id, into_name)] {
                let (meeting, now, _) = speaker(db, id)?;
                same(&meeting, meeting_id)?;
                same(&now, name)?;
            }
            edits::merge(db, from_id, into_id)?;
            Ok(Undo::Merge(Edit::latest(db, meeting_id)?))
        }
        ProposedChange::Passage {
            meeting_id,
            segment_id,
            before,
            after,
            ..
        } => {
            let (meeting, now) = passage(db, segment_id)?;
            same(&meeting, meeting_id)?;
            same(&now.text, before)?;
            if before == after {
                return Err(nothing_new().into());
            }
            edits::edit_text(db, segment_id, after)?;
            Ok(Undo::Passage {
                edit: Edit::latest(db, meeting_id)?,
                before: Box::new(now),
                after: Box::new(passage(db, segment_id)?.1),
            })
        }
        ProposedChange::Notes { .. }
        | ProposedChange::Summarise { .. }
        | ProposedChange::TranscribeAgain { .. }
        | ProposedChange::DeleteMeeting { .. }
        | ProposedChange::Open { .. } => {
            Err(md_types::AppError::internal("This change is made elsewhere.").into())
        }
    }
}

fn delete_folder(db: &Connection, id: &str, name: &str) -> R<Undo> {
    let (now, created_at_ms, icon, color): (String, _, _, _) = or_changed(db.query_row(
        "SELECT name, created_at_ms, icon, color FROM folders WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, named(r, 2)?, named(r, 3)?)),
    ))?;
    same(now.as_str(), name)?;
    let meetings = db
        .prepare("SELECT id FROM meetings WHERE folder_id = ?1")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    folders::delete(db, id)?;
    Ok(Undo::DeletedFolder {
        id: id.to_owned(),
        name: now,
        created_at_ms,
        meetings,
        icon,
        color,
    })
}

pub(super) fn undo(db: &Connection, undo: &Undo) -> R<()> {
    match undo {
        Undo::Library(plan) => undo_plan(db, plan),
        Undo::CreatedFolder { id, name } => {
            same(&folder_name(db, id)?, name)?;
            // Those in the Trash count: restored, they belong here again.
            let (used, shown): (u32, u32) = db.query_row(
                "SELECT count(*), count(*) FILTER (WHERE trashed_at_ms IS NULL)
                 FROM meetings WHERE folder_id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if shown > 0 {
                return Err(state("There are meetings in this folder now, so it stays.").into());
            }
            if used > 0 {
                return Err(state(
                    "Meetings of this folder are in the Trash, so it stays. \
                     Delete them there for good, or delete the folder yourself.",
                )
                .into());
            }
            folders::delete(db, id)
        }
        Undo::RenamedFolder { id, before, after } => {
            same(&folder_name(db, id)?, after)?;
            folders::rename(db, id, before)
        }
        Undo::DeletedFolder {
            id,
            name,
            created_at_ms,
            meetings,
            icon,
            color,
        } => {
            let key = fold(name);
            folders::check_unused(db, &key, "")?;
            db.execute(
                "INSERT INTO folders (id, name, name_key, created_at_ms, icon, color)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (id, name, key, created_at_ms, name_of(icon), name_of(color)),
            )?;
            for meeting in meetings {
                let rows = db.execute(
                    "UPDATE meetings SET folder_id = ?2 WHERE id = ?1 AND folder_id IS NULL",
                    (meeting, id),
                )?;
                if rows == 0 {
                    return Err(changed_since().into());
                }
            }
            Ok(())
        }
        Undo::Summary {
            meeting_id,
            before,
            after,
            docs,
        } => {
            let now = summary(db, meeting_id)?;
            let (old, new) = docs.clone().unzip();
            same(&now.doc, &new)?;
            same(&content(&now.written()), &content(after))?;
            summaries::save(db, meeting_id, &now.back_to(before, old))
        }
        // Changes of one answer may be undone in any order: what is not the
        // latest step is put back as a new one, if nobody touched it.
        Undo::Speaker {
            edit,
            speaker_id,
            before,
            after,
            renamed,
        } => {
            if edit.is_latest(db)? {
                return edit.undo(db);
            }
            same(&speaker(db, speaker_id)?.1, after)?;
            edits::name_speaker(db, speaker_id, before, *renamed).map(|_| ())
        }
        Undo::Passage {
            edit,
            before,
            after,
        } => {
            if edit.is_latest(db)? {
                return edit.undo(db);
            }
            let now = passage(db, &before.id)?.1;
            same(&(&now.text, now.edited), &(&after.text, after.edited))?;
            edits::restore_text(db, before).map(|_| ())
        }
        Undo::Merge(edit) => {
            if edit.is_latest(db)? {
                return edit.undo(db);
            }
            Err(
                state("The transcript has been changed since. Undo the newer changes first.")
                    .into(),
            )
        }
        Undo::Notes(_) => Err(md_types::AppError::internal("Notes are undone elsewhere.").into()),
    }
}
