//! A summary in the hands of a person: changing it, and bringing back what
//! was replaced.

use super::document::{content, from_content, outline, to_content, with_content, Part};
use super::patch::patched;
use crate::db::{json, to_json};
use crate::error::{invalid, not_found, state, R};
use crate::meetings;
use crate::notes::{document as notes, markdown};
use crate::search::{excerpt, fold};
use crate::store::now_ms;
use crate::Store;
use md_types::{Result, Summary, SummaryContent, SummaryDocument, SummarySaved, SummaryVersion};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OptionalExtension, Row};
use serde_json::Value;

/// Earlier summaries kept for one meeting.
const MAX_VERSIONS: usize = 50;
/// Characters shown of an earlier one.
const OPENING: usize = 90;

/// A summary as it is saved.
pub(crate) struct Kept {
    /// What a model wrote, or with `doc`, what that comes to.
    written: Summary,
    /// Since a person changed it.
    pub doc: Option<Value>,
    edited_at_ms: Option<i64>,
    outdated: bool,
}

/// `content, doc, edited_at_ms, outdated`, starting at a column.
fn kept(r: &Row, at: usize) -> rusqlite::Result<Kept> {
    Ok(Kept {
        written: json(r, at)?,
        doc: match r.get_ref(at + 1)? {
            ValueRef::Null => None,
            _ => Some(json(r, at + 1)?),
        },
        edited_at_ms: r.get(at + 2)?,
        outdated: r.get(at + 3)?,
    })
}

impl Kept {
    /// Names that may stand behind a to-do as its owner.
    fn names(&self, db: &Connection, meeting_id: &str) -> R<Vec<String>> {
        let mut names = db
            .prepare_cached("SELECT name FROM speakers WHERE meeting_id = ?1")?
            .query_map([meeting_id], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        let owners = self.written.actions.iter();
        names.extend(owners.filter_map(|a| a.owner.clone()));
        Ok(names)
    }

    /// What it says now.
    pub fn summary(&self, db: &Connection, meeting_id: &str) -> R<Summary> {
        let mut summary = match &self.doc {
            None => self.written.clone(),
            Some(doc) => {
                let names = self.names(db, meeting_id)?;
                with_content(&self.written, to_content(doc, &names))
            }
        };
        summary.outdated = self.outdated;
        Ok(summary)
    }

    pub fn document(&self) -> Value {
        match &self.doc {
            Some(doc) => doc.clone(),
            None => from_content(&content(&self.written)),
        }
    }

    pub fn written(&self) -> Summary {
        self.written.clone()
    }

    /// As it was before a change. Whether it is outdated stays as it is.
    pub fn back_to(&self, written: &Summary, doc: Option<Value>) -> Self {
        Self {
            written: written.clone(),
            doc,
            edited_at_ms: self.edited_at_ms,
            outdated: self.outdated,
        }
    }

    /// The same with the lines of `after`, and nothing else touched.
    pub fn changed(&self, after: &SummaryContent) -> Self {
        Self {
            written: with_content(&self.written, after.clone()),
            doc: self.doc.as_ref().map(|doc| patched(doc, after)),
            edited_at_ms: self.edited_at_ms.map(|_| now_ms()),
            outdated: self.outdated,
        }
    }
}

pub(crate) fn load(db: &Connection, meeting_id: &str) -> R<Option<Kept>> {
    Ok(db
        .prepare_cached(
            "SELECT content, doc, edited_at_ms, outdated FROM summaries
             WHERE meeting_id = ?1 AND content IS NOT NULL",
        )?
        .query_row([meeting_id], |r| kept(r, 0))
        .optional()?)
}

/// Replaces the summary. `state` is left alone.
pub(crate) fn save(db: &Connection, meeting_id: &str, summary: &Kept) -> R<()> {
    let checked = summary.doc.as_ref().map(check).transpose()?;
    let text = checked.as_ref().map(|d| d.runs.join("\n"));
    db.execute(
        "UPDATE summaries SET content = ?2, doc = ?3, edited_at_ms = ?4, outdated = ?5,
             doc_text = ?6, doc_search = ?7, revision = revision + 1
         WHERE meeting_id = ?1",
        (
            meeting_id,
            to_json(&summary.written)?,
            checked.map(|d| d.json),
            summary.edited_at_ms,
            summary.outdated,
            &text,
            text.as_deref().map(fold),
        ),
    )?;
    Ok(())
}

/// Replaces it with what a model wrote just now, and keeps the old one.
pub(super) fn replace(db: &Connection, meeting_id: &str, new: &Summary, outdated: bool) -> R<()> {
    if let Some(old) = load(db, meeting_id)? {
        keep(db, meeting_id, &old)?;
    }
    let new = Kept {
        written: new.clone(),
        doc: None,
        edited_at_ms: None,
        outdated,
    };
    save(db, meeting_id, &new)
}

/// The rules of the notes, without what only the notes can hold.
fn check(doc: &Value) -> Result<notes::Document> {
    let checked = notes::check_or_none(doc)?;
    if checked.pictures.is_empty() && checked.files.is_empty() {
        return Ok(checked);
    }
    Err(invalid(
        "Pictures and files cannot be added to a summary. Add them to My thoughts.",
    ))
}

/// Puts one among the earlier ones, unless it is the newest of them already.
fn keep(db: &Connection, meeting_id: &str, old: &Kept) -> R<()> {
    let doc = old.doc.as_ref().map(to_json).transpose()?;
    let written = to_json(&old.written)?;
    let newest: Option<(String, Option<String>)> = db
        .prepare_cached(
            "SELECT content, doc FROM summary_versions WHERE meeting_id = ?1
             ORDER BY id DESC LIMIT 1",
        )?
        .query_row([meeting_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    if newest.is_some_and(|n| n == (written.clone(), doc.clone())) {
        return Ok(());
    }
    db.execute(
        "INSERT INTO summary_versions (meeting_id, content, doc, edited_at_ms, outdated)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        (meeting_id, written, doc, old.edited_at_ms, old.outdated),
    )?;
    db.execute(
        "DELETE FROM summary_versions WHERE meeting_id = ?1 AND id NOT IN
             (SELECT id FROM summary_versions WHERE meeting_id = ?1 ORDER BY id DESC LIMIT ?2)",
        (meeting_id, MAX_VERSIONS),
    )?;
    Ok(())
}

fn opening(doc: &Value) -> String {
    let lines = outline(doc).lines;
    let line = lines.first().map(|l| l.text.trim()).unwrap_or_default();
    if line.chars().count() <= OPENING {
        return line.to_owned();
    }
    let cut: String = line.chars().take(OPENING).collect();
    // Between words, because a letter may be several characters.
    let end = cut.rfind(char::is_whitespace).unwrap_or(cut.len());
    format!("{}…", cut[..end].trim_end())
}

fn versions(db: &Connection, meeting_id: &str) -> R<Vec<SummaryVersion>> {
    let mut statement = db.prepare_cached(
        "SELECT id, content, doc, edited_at_ms, outdated FROM summary_versions
         WHERE meeting_id = ?1 ORDER BY id DESC",
    )?;
    let rows = statement.query_map([meeting_id], |r| {
        let old = kept(r, 1)?;
        Ok(SummaryVersion {
            id: r.get(0)?,
            at_ms: old.edited_at_ms.unwrap_or(old.written.at_ms),
            edited: old.doc.is_some(),
            opening: opening(&old.document()),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn revision(db: &Connection, meeting_id: &str) -> R<i64> {
    Ok(db
        .prepare_cached("SELECT revision FROM summaries WHERE meeting_id = ?1")?
        .query_row([meeting_id], |r| r.get(0))
        .optional()?
        .unwrap_or(0))
}

fn document(db: &Connection, meeting_id: &str) -> R<SummaryDocument> {
    meetings::load(db, meeting_id)?;
    let now = load(db, meeting_id)?;
    Ok(SummaryDocument {
        meeting_id: meeting_id.to_owned(),
        edited: now.as_ref().is_some_and(|s| s.doc.is_some()),
        doc: now.map(|s| s.document()),
        revision: revision(db, meeting_id)?,
        versions: versions(db, meeting_id)?,
    })
}

/// The overview, for a line about the meeting. One that a person left without
/// an overview starts with whatever it says first.
pub(crate) fn about(written: &str, doc: Option<&str>) -> Option<String> {
    if let Some(doc) = doc {
        let doc: Value = serde_json::from_str(doc).ok()?;
        let lines = outline(&doc).lines;
        let overview = lines.iter().filter(|l| l.part == Part::Overview);
        let text = overview
            .map(|l| l.text.trim())
            .collect::<Vec<_>>()
            .join(" ");
        return Some(if text.is_empty() { opening(&doc) } else { text });
    }
    let summary: Summary = serde_json::from_str(written).ok()?;
    Some(summary.overview)
}

/// Where the words of a changed summary match, as one line.
pub(crate) fn first_match(db: &Connection, meeting_id: &str, needle: &str) -> R<Option<String>> {
    let text = db
        .prepare_cached(
            "SELECT doc_text FROM summaries WHERE meeting_id = ?1 AND instr(doc_search, ?2) > 0",
        )?
        .query_row((meeting_id, needle), |r| r.get::<_, String>(0))
        .optional()?;
    Ok(text.map(|t| {
        let line = t.split_whitespace().collect::<Vec<_>>().join(" ");
        excerpt(&line, needle)
    }))
}

impl Store {
    pub fn summary_document(&self, meeting_id: &str) -> Result<SummaryDocument> {
        self.0.read(|db| document(db, meeting_id))
    }

    /// Saves what a person made of the summary they saw as `seen`. If that was
    /// replaced meanwhile, the newer one stays and theirs is kept as an
    /// earlier one. The first change keeps what the model wrote.
    pub fn save_summary_document(
        &self,
        meeting_id: &str,
        doc: &Value,
        seen: i64,
    ) -> Result<SummarySaved> {
        let checked = check(doc)?;
        let doc: Value = serde_json::from_str(&checked.json)
            .map_err(|_| md_types::AppError::internal("A summary could not be saved."))?;
        self.0.write(|tx| {
            meetings::load(tx, meeting_id)?;
            let now = load(tx, meeting_id)?
                .ok_or_else(|| state("There is no summary of this meeting to change."))?;
            let new = Kept {
                written: now.written.clone(),
                doc: Some(doc),
                edited_at_ms: Some(now_ms()),
                outdated: now.outdated,
            };
            let replaced = revision(tx, meeting_id)? != seen && now.doc != new.doc;
            if replaced {
                keep(tx, meeting_id, &new)?;
            } else {
                if now.doc.is_none() {
                    keep(tx, meeting_id, &now)?;
                }
                save(tx, meeting_id, &new)?;
            }
            Ok(SummarySaved {
                revision: revision(tx, meeting_id)?,
                replaced,
            })
        })
    }

    /// Brings an earlier summary back. The present one takes its place among
    /// the earlier ones.
    pub fn restore_summary_version(&self, meeting_id: &str, id: i64) -> Result<SummaryDocument> {
        self.0.write(|tx| {
            let old = tx
                .query_row(
                    "SELECT content, doc, edited_at_ms, outdated FROM summary_versions
                     WHERE id = ?1 AND meeting_id = ?2",
                    (id, meeting_id),
                    |r| kept(r, 0),
                )
                .optional()?
                .ok_or_else(not_found)?;
            if let Some(now) = load(tx, meeting_id)? {
                keep(tx, meeting_id, &now)?;
            }
            tx.execute("DELETE FROM summary_versions WHERE id = ?1", [id])?;
            save(tx, meeting_id, &old)?;
            document(tx, meeting_id)
        })
    }

    /// Markdown of every block, with a person's headings, lists and ticks: all
    /// that the summary says. Empty when there is none.
    pub fn summary_blocks(&self, meeting_id: &str) -> Result<Vec<String>> {
        let now = self.0.read(|db| load(db, meeting_id))?;
        Ok(now
            .map(|s| markdown::blocks(&s.document()))
            .unwrap_or_default())
    }

    /// The document that a proposed change to the summary would leave.
    pub fn preview_summary(&self, meeting_id: &str, after: &SummaryContent) -> Result<Value> {
        let now = self.0.read(|db| load(db, meeting_id))?;
        let now = now.ok_or_else(not_found)?;
        Ok(now.changed(after).document())
    }
}
