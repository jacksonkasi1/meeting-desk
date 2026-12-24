//! Corrections to a transcript. Each one saves what it replaced, and `undo`
//! puts back the most recent. Segment ids and `original_speaker_id` never
//! change.

use crate::db::{json, to_json};
use crate::error::{invalid, not_found, R};
use crate::meetings::{clean_name, found};
use crate::search::fold;
use crate::store::now_ms;
use crate::transcript::load_segment;
use crate::versions::{apply_snapshot, ensure_original, record_version, Snapshot};
use crate::Store;
use md_types::{Result, ReviewReason, Segment};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Older edits can no longer be undone.
const MAX_UNDO: u32 = 500;
const MAX_TEXT: usize = 100_000;

/// The state before one edit.
#[derive(Serialize, Deserialize)]
enum Before {
    Segment {
        segment: Box<Segment>,
        created_speaker: Option<String>,
    },
    Rename {
        speaker: String,
        name: String,
        renamed: bool,
    },
    Merge {
        from: String,
        segments: Vec<String>,
    },
    Restore {
        snapshot: Snapshot,
    },
}

pub(crate) fn remember_restore(db: &Connection, meeting_id: &str, snapshot: Snapshot) -> R<()> {
    remember(db, meeting_id, &Before::Restore { snapshot })
}

fn remember(db: &Connection, meeting_id: &str, before: &Before) -> R<()> {
    db.execute(
        "INSERT INTO transcript_revisions (meeting_id, at_ms, before) VALUES (?1, ?2, ?3)",
        (meeting_id, now_ms(), to_json(before)?),
    )?;
    db.execute(
        "DELETE FROM transcript_revisions WHERE meeting_id = ?1 AND id <=
             (SELECT id FROM transcript_revisions WHERE meeting_id = ?1 ORDER BY id DESC LIMIT 1 OFFSET ?2)",
        (meeting_id, MAX_UNDO),
    )?;
    Ok(())
}

fn save_segment(db: &Connection, s: &Segment) -> R<()> {
    found(db.execute(
        "UPDATE transcript_segments SET speaker_id = ?2, text = ?3, text_search = ?4, edited = ?5, review = ?6
         WHERE id = ?1",
        (&s.id, &s.speaker_id, &s.text, fold(&s.text), s.edited, to_json(&s.review)?),
    )?)
}

/// Applies `change` to a segment and remembers it if something changed.
fn change_segment(
    db: &Connection,
    id: &str,
    created_speaker: Option<String>,
    version_label: Option<&str>,
    change: impl FnOnce(&mut Segment),
) -> R<String> {
    let (meeting_id, before) = load_segment(db, id)?;
    let mut after = before.clone();
    change(&mut after);
    if after != before {
        if version_label.is_some() {
            ensure_original(db, &meeting_id)?;
        }
        save_segment(db, &after)?;
        remember(
            db,
            &meeting_id,
            &Before::Segment {
                segment: Box::new(before),
                created_speaker,
            },
        )?;
        if let Some(label) = version_label {
            record_version(db, &meeting_id, label)?;
        }
    }
    Ok(meeting_id)
}

/// A person's choice settles who is speaking.
fn assign(segment: &mut Segment, speaker_id: Option<&str>) {
    segment.speaker_id = speaker_id.map(Into::into);
    if speaker_id.is_some() {
        segment
            .review
            .retain(|r| *r != ReviewReason::UncertainSpeaker);
    }
}

/// The meeting, name and renamed flag of a speaker that is not merged away.
fn load_speaker(db: &Connection, id: &str) -> R<(String, String, bool)> {
    Ok(db.query_row(
        "SELECT s.meeting_id, s.name, s.renamed FROM speakers s
         JOIN meetings m ON m.id = s.meeting_id AND m.trashed_at_ms IS NULL
         WHERE s.id = ?1 AND s.merged_into IS NULL",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?)
}

pub(crate) fn edit_text(db: &Connection, id: &str, text: &str) -> R<String> {
    if text.len() > MAX_TEXT {
        return Err(invalid("That passage is too long.").into());
    }
    change_segment(db, id, None, Some("Edited text"), |s| {
        if s.text != text {
            s.text = text.into();
            s.edited = true;
            s.review.retain(|r| *r != ReviewReason::LowConfidence);
        }
    })
}

/// Gives a passage back the words of `earlier`, as one more edit. Of the
/// review reasons only the one that new words settle comes back with them:
/// flags and speakers may have been changed since.
pub(crate) fn restore_text(db: &Connection, earlier: &Segment) -> R<String> {
    change_segment(db, &earlier.id, None, Some("Edited text"), |s| {
        s.text.clone_from(&earlier.text);
        s.edited = earlier.edited;
        let unsure = ReviewReason::LowConfidence;
        if earlier.review.contains(&unsure) && !s.review.contains(&unsure) {
            s.review.push(unsure);
        }
    })
}

pub(crate) fn name_speaker(db: &Connection, id: &str, name: &str, by_person: bool) -> R<String> {
    let name = clean_name(name)?;
    let (meeting_id, old, renamed) = load_speaker(db, id)?;
    if old != name {
        ensure_original(db, &meeting_id)?;
        db.execute(
            "UPDATE speakers SET name = ?2, renamed = ?3 WHERE id = ?1",
            (id, name, by_person),
        )?;
        remember(
            db,
            &meeting_id,
            &Before::Rename {
                speaker: id.into(),
                name: old,
                renamed,
            },
        )?;
        record_version(db, &meeting_id, "Renamed speaker")?;
    }
    Ok(meeting_id)
}

pub(crate) fn merge(db: &Connection, from: &str, into: &str) -> R<String> {
    if from == into {
        return Err(invalid("Choose two different speakers.").into());
    }
    let meeting_id = load_speaker(db, from)?.0;
    if load_speaker(db, into)?.0 != meeting_id {
        return Err(invalid("Those speakers belong to different meetings.").into());
    }
    ensure_original(db, &meeting_id)?;
    let segments = db
        .prepare(
            "UPDATE transcript_segments SET speaker_id = ?2 WHERE speaker_id = ?1 RETURNING id",
        )?
        .query_map([from, into], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    db.execute(
        "UPDATE speakers SET merged_into = ?2 WHERE id = ?1",
        [from, into],
    )?;
    remember(
        db,
        &meeting_id,
        &Before::Merge {
            from: from.into(),
            segments,
        },
    )?;
    record_version(db, &meeting_id, "Merged speakers")?;
    Ok(meeting_id)
}

/// The number of the edit that `undo_latest` would reverse.
pub(crate) fn latest_edit(db: &Connection, meeting_id: &str) -> R<Option<i64>> {
    Ok(db.query_row(
        "SELECT max(id) FROM transcript_revisions WHERE meeting_id = ?1",
        [meeting_id],
        |r| r.get(0),
    )?)
}

pub(crate) fn undo_latest(tx: &Connection, meeting_id: &str) -> R<bool> {
    crate::meetings::load(tx, meeting_id).map_err(|_| not_found())?;
    let last = tx
        .query_row(
            "SELECT id, before FROM transcript_revisions WHERE meeting_id = ?1
             ORDER BY id DESC LIMIT 1",
            [meeting_id],
            |r| Ok((r.get::<_, i64>(0)?, json::<Before>(r, 1)?)),
        )
        .optional()?;
    let Some((revision, before)) = last else {
        return Ok(false);
    };
    match before {
        Before::Segment {
            segment,
            created_speaker,
        } => {
            save_segment(tx, &segment)?;
            if let Some(speaker) = created_speaker {
                tx.execute("DELETE FROM speakers WHERE id = ?1", [speaker])?;
            }
        }
        Before::Rename {
            speaker,
            name,
            renamed,
        } => {
            found(tx.execute(
                "UPDATE speakers SET name = ?2, renamed = ?3 WHERE id = ?1",
                (speaker, name, renamed),
            )?)?;
        }
        Before::Merge { from, segments } => {
            found(tx.execute(
                "UPDATE speakers SET merged_into = NULL WHERE id = ?1",
                [&from],
            )?)?;
            for segment in segments {
                tx.execute(
                    "UPDATE transcript_segments SET speaker_id = ?2 WHERE id = ?1",
                    [&segment, &from],
                )?;
            }
        }
        Before::Restore { snapshot } => {
            apply_snapshot(tx, meeting_id, &snapshot)?;
        }
    }
    tx.execute("DELETE FROM transcript_revisions WHERE id = ?1", [revision])?;
    Ok(true)
}

/// Every edit returns the id of the meeting it changed.
impl Store {
    /// Replaces a passage's text, which also settles low confidence.
    pub fn edit_segment(&self, id: &str, text: &str) -> Result<String> {
        self.0.write(|tx| edit_text(tx, id, text))
    }

    /// Gives a passage to another speaker of the same meeting, or to nobody.
    pub fn reassign_segment(&self, id: &str, speaker_id: Option<&str>) -> Result<String> {
        self.0.write(|tx| {
            if let Some(speaker) = speaker_id {
                if load_speaker(tx, speaker)?.0 != load_segment(tx, id)?.0 {
                    return Err(invalid("That speaker belongs to another meeting.").into());
                }
            }
            change_segment(tx, id, None, Some("Changed speaker"), |s| {
                assign(s, speaker_id)
            })
        })
    }

    pub fn reassign_to_new_speaker(&self, id: &str, name: &str) -> Result<String> {
        let name = clean_name(name)?;
        self.0.write(|tx| {
            let meeting_id = load_segment(tx, id)?.0;
            ensure_original(tx, &meeting_id)?;
            let speaker = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO speakers (id, meeting_id, name, renamed, color) VALUES (?1, ?2, ?3, 1,
                     (SELECT coalesce(max(color) + 1, 0) FROM speakers WHERE meeting_id = ?2))",
                (&speaker, &meeting_id, name),
            )?;
            change_segment(tx, id, Some(speaker.clone()), Some("Added speaker"), |s| {
                assign(s, Some(&speaker))
            })
        })
    }

    /// Adds a manual flag, or clears every review reason because a person has
    /// checked the passage.
    pub fn set_flag(&self, id: &str, flagged: bool) -> Result<String> {
        self.0.write(|tx| {
            change_segment(tx, id, None, None, |s| {
                if !flagged {
                    s.review.clear();
                } else if !s.review.contains(&ReviewReason::Manual) {
                    s.review.push(ReviewReason::Manual);
                }
            })
        })
    }

    pub fn rename_speaker(&self, id: &str, name: &str) -> Result<String> {
        self.0.write(|tx| name_speaker(tx, id, name, true))
    }

    /// Moves every passage of `from` to `into`, which keeps its name.
    pub fn merge_speakers(&self, from: &str, into: &str) -> Result<String> {
        self.0.write(|tx| merge(tx, from, into))
    }

    /// Reverses the latest edit. Returns false when there is none.
    pub fn undo(&self, meeting_id: &str) -> Result<bool> {
        self.0.write(|tx| undo_latest(tx, meeting_id))
    }
}
