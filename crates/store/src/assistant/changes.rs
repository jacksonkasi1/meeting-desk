//! The changes an answer proposes, and what became of each.

use super::apply::{self, Undo};
use crate::db::{json, name_of, named, to_json};
use crate::error::{changed_since, invalid, state, R};
use crate::Store;
use crate::{notes, trash};
use md_types::{AppPlace, AssistantChange, ChangeState, NotesUndo, ProposedChange, Result};
use rusqlite::{Connection, Row};
use uuid::Uuid;

struct Saved {
    state: ChangeState,
    what: ProposedChange,
    undo: Option<Undo>,
}

fn change(r: &Row) -> rusqlite::Result<AssistantChange> {
    let state = named(r, 1)?;
    Ok(AssistantChange {
        id: r.get(0)?,
        state,
        can_undo: state == ChangeState::Applied && r.get(2)?,
        what: json(r, 3)?,
    })
}

const CHANGE: &str = "SELECT id, state, undo IS NOT NULL, what FROM message_changes";

pub(super) fn of(db: &Connection, message_id: &str) -> R<Vec<AssistantChange>> {
    let sql = format!("{CHANGE} WHERE message_id = ?1 ORDER BY position");
    let mut statement = db.prepare_cached(&sql)?;
    let rows = statement.query_map([message_id], change)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(super) fn any(db: &Connection, message_id: &str, state: ChangeState) -> R<bool> {
    Ok(db.query_row(
        "SELECT EXISTS (SELECT 1 FROM message_changes WHERE message_id = ?1 AND state = ?2)",
        (message_id, name_of(&state)),
        |r| r.get(0),
    )?)
}

pub(super) fn add(db: &Connection, message_id: &str, changes: &[ProposedChange]) -> R<()> {
    let mut insert = db.prepare_cached(
        "INSERT INTO message_changes (id, message_id, position, what) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for (position, what) in changes.iter().enumerate() {
        let id = Uuid::new_v4().to_string();
        insert.execute((id, message_id, position, to_json(what)?))?;
    }
    Ok(())
}

/// Ids of the meetings a change is about.
pub(super) fn meetings(what: &ProposedChange) -> Vec<&str> {
    use ProposedChange as P;
    match what {
        P::Library { plan } => plan.changes.iter().map(|c| c.meeting_id.as_str()).collect(),
        P::Summary { meeting_id, .. }
        | P::Notes { meeting_id, .. }
        | P::Speaker { meeting_id, .. }
        | P::MergeSpeakers { meeting_id, .. }
        | P::Passage { meeting_id, .. } => vec![meeting_id],
        P::Summarise { meetings } => meetings.iter().map(|m| m.meeting_id.as_str()).collect(),
        P::TranscribeAgain { meeting } | P::DeleteMeeting { meeting } => vec![&meeting.meeting_id],
        P::Open {
            place: AppPlace::Meeting { meeting, .. },
        } => vec![&meeting.meeting_id],
        P::CreateFolder { .. }
        | P::RenameFolder { .. }
        | P::DeleteFolder { .. }
        | P::Open { .. } => vec![],
    }
}

/// Whether the window or the writer performs it, so only its state is kept.
fn done_elsewhere(what: &ProposedChange) -> bool {
    use ProposedChange as P;
    matches!(
        what,
        P::Notes { .. }
            | P::Summarise { .. }
            | P::TranscribeAgain { .. }
            | P::DeleteMeeting { .. }
            | P::Open { .. }
    )
}

fn load(db: &Connection, message_id: &str, id: &str) -> R<Saved> {
    let (state, what, undo) = db.query_row(
        "SELECT state, what, undo FROM message_changes WHERE id = ?1 AND message_id = ?2",
        (id, message_id),
        |r| Ok((named(r, 0)?, json(r, 1)?, super::optional(r, 2)?)),
    )?;
    Ok(Saved { state, what, undo })
}

fn save(db: &Connection, id: &str, saved: &Saved) -> R<AssistantChange> {
    db.execute(
        "UPDATE message_changes SET state = ?2, what = ?3, undo = ?4 WHERE id = ?1",
        (
            id,
            name_of(&saved.state),
            to_json(&saved.what)?,
            saved.undo.as_ref().map(to_json).transpose()?,
        ),
    )?;
    Ok(db.query_row(&format!("{CHANGE} WHERE id = ?1"), [id], change)?)
}

/// A meeting in the Trash stays as it is. Plans leave it out by themselves.
fn check_present(db: &Connection, what: &ProposedChange) -> R<()> {
    if matches!(what, ProposedChange::Library { .. }) {
        return Ok(());
    }
    for id in meetings(what) {
        if trash::holds(db, id)? {
            return Err(changed_since().into());
        }
    }
    Ok(())
}

/// One that was undone may be applied once more.
fn check_open(state_now: ChangeState) -> Result<()> {
    match state_now {
        ChangeState::Proposed | ChangeState::Undone => Ok(()),
        ChangeState::Applied => Err(state("This change has been made already.")),
        ChangeState::Rejected => Err(state("This change was declined.")),
    }
}

fn check_applied(state_now: ChangeState) -> Result<()> {
    if state_now == ChangeState::Applied {
        return Ok(());
    }
    Err(state("This change is not in effect."))
}

/// Leaves out what a person does not want of a plan.
fn without(what: &mut ProposedChange, skip: &[u32]) -> Result<()> {
    if skip.is_empty() {
        return Ok(());
    }
    let ProposedChange::Library { plan } = what else {
        return Err(invalid("Only a plan has parts to leave out."));
    };
    let mut position = 0;
    plan.changes.retain(|_| {
        position += 1;
        !skip.contains(&(position - 1))
    });
    if plan.changes.is_empty() {
        return Err(invalid("Choose at least one change."));
    }
    Ok(())
}

impl Store {
    /// Makes a proposed change, if what it changes is still as it was then.
    /// `skip` holds positions in a library plan; what is left is kept as the
    /// plan. Not for what the window or the writer performs.
    pub fn apply_change(
        &self,
        message_id: &str,
        change_id: &str,
        skip: &[u32],
    ) -> Result<AssistantChange> {
        self.0.write(|tx| {
            let mut saved = load(tx, message_id, change_id)?;
            check_open(saved.state)?;
            without(&mut saved.what, skip)?;
            check_present(tx, &saved.what)?;
            saved.undo = Some(apply::apply(tx, &saved.what)?);
            saved.state = ChangeState::Applied;
            save(tx, change_id, &saved)
        })
    }

    /// Puts back what an applied change replaced, unless that was changed
    /// since.
    pub fn undo_change(&self, message_id: &str, change_id: &str) -> Result<AssistantChange> {
        self.0.write(|tx| {
            let mut saved = load(tx, message_id, change_id)?;
            check_applied(saved.state)?;
            check_present(tx, &saved.what)?;
            let undo = saved
                .undo
                .take()
                .ok_or_else(|| state("This change cannot be undone."))?;
            apply::undo(tx, &undo)?;
            saved.state = ChangeState::Undone;
            save(tx, change_id, &saved)
        })
    }

    /// Notes what became of a change that was declined, or that the window or
    /// the writer performed. `notes` is what undoing one to the notes needs.
    pub fn settle_change(
        &self,
        message_id: &str,
        change_id: &str,
        to: ChangeState,
        notes: Option<&NotesUndo>,
    ) -> Result<AssistantChange> {
        self.0.write(|tx| {
            let mut saved = load(tx, message_id, change_id)?;
            let elsewhere = done_elsewhere(&saved.what);
            match to {
                ChangeState::Rejected if saved.state == ChangeState::Rejected => {}
                ChangeState::Rejected => check_open(saved.state)?,
                ChangeState::Applied if elsewhere => check_open(saved.state)?,
                ChangeState::Undone if matches!(saved.what, ProposedChange::Notes { .. }) => {
                    check_applied(saved.state)?;
                }
                _ => return Err(state("This change cannot be settled that way.").into()),
            }
            saved.state = to;
            saved.undo = match notes {
                Some(undo) if to == ChangeState::Applied => {
                    if !matches!(saved.what, ProposedChange::Notes { .. }) {
                        return Err(invalid("Only a change to notes keeps notes.").into());
                    }
                    for doc in [&undo.before, &undo.after] {
                        notes::check_kept(doc)?;
                    }
                    Some(Undo::Notes(undo.clone()))
                }
                _ => None,
            };
            save(tx, change_id, &saved)
        })
    }

    /// The notes around a change the window made, while it is in effect.
    pub fn notes_change_undo(&self, message_id: &str, change_id: &str) -> Result<NotesUndo> {
        self.0.read(|db| {
            let saved = load(db, message_id, change_id)?;
            check_applied(saved.state)?;
            match saved.undo {
                Some(Undo::Notes(undo)) => Ok(undo),
                _ => Err(state("This change cannot be undone.").into()),
            }
        })
    }
}
