//! "Get my notes about the rent": the person's own words, just as they stand.
//! No model is asked, so nothing can be left out, changed or made up.

use super::chat::{cut, search_words};
use super::kind::{ADD, DRAFT, NOTES, POINTS, REMOVE, REWORD, SUMMARY};
use super::request::{appears, words, Request};
use super::scope::says_this;
use super::sources::{excerpt, without_numbers};
use super::{say, Mind, Question, Reply};
use crate::text::{day, plain};
use md_types::*;

/// Characters of one block, and of all of them.
const BLOCK: usize = 600;
const ALL: usize = 8000;

/// Words that say what to do and not what to look for.
const TASK: &[&str] = &[
    "get",
    "fetch",
    "bring",
    "pull",
    "read",
    "see",
    "note",
    "notes",
    "notepad",
    "thoughts",
    "quick",
    "own",
    "everything",
    "every",
    "wrote",
    "written",
    "took",
    "taken",
    "related",
    "regarding",
    "containing",
    "want",
    "need",
    "you",
];

pub fn asks(r: &Request) -> bool {
    if !r.has(NOTES)
        || [ADD, DRAFT, REMOVE, REWORD, SUMMARY, POINTS]
            .iter()
            .any(|w| r.has(w))
    {
        return false;
    }
    let own = r.has(&[
        "my",
        "quick note",
        "quick notes",
        "all notes",
        "notes all",
        "என்",
        "मेरे",
        "मेरी",
    ]);
    r.starts_with(&["get", "fetch", "show", "find", "pull", "bring"])
        || own && r.starts_with(&["give", "list", "read", "see", "all", "my"])
        || r.has(&["எடுத்து", "காட்டு", "காண்பி", "दिखा", "निकाल"])
}

/// One meeting's notes or one quick note.
struct Found {
    title: String,
    at_ms: i64,
    blocks: Vec<String>,
    meeting_id: Option<String>,
}

pub fn fetch(mind: &mut Mind, q: &Question) -> Result<Reply> {
    let r = &q.request;
    let l = q.language;
    let this = q.reach.this.as_ref().filter(|_| says_this(r));
    let entries = match this {
        Some(this) => std::slice::from_ref(this),
        None => q.reach.in_time(),
    };
    let mut all = vec![];
    if !r.has(&["quick note", "quick notes"]) {
        for entry in entries {
            mind.cancel.check()?;
            all.push(Found {
                title: entry.title.clone(),
                at_ms: entry.created_at_ms,
                blocks: mind.store.notes_blocks(&entry.meeting_id)?,
                meeting_id: Some(entry.meeting_id.clone()),
            });
        }
    }
    if q.reach.everything && this.is_none() {
        for note in mind.store.quick_notes(None)? {
            if !q.reach.holds(note.updated_at_ms) {
                continue;
            }
            all.push(Found {
                title: note.title.clone(),
                at_ms: note.updated_at_ms,
                blocks: mind.store.quick_note_blocks(&note.id)?,
                meeting_id: None,
            });
            // So that the answer goes when that meeting does.
            mind.reads(note.meeting_id.as_deref());
        }
    }
    for found in &mut all {
        found
            .blocks
            .retain(|b| b.chars().any(char::is_alphanumeric));
    }
    all.retain(|f| !f.blocks.is_empty());

    let mut wanted: Vec<String> = search_words(q);
    // Only what this request says, not the one before.
    let said = words(&r.text);
    wanted.retain(|w| said.contains(w) && !TASK.contains(&w.as_str()) && !is_note(w));
    let found = matching(all, &wanted);
    if found.is_empty() {
        return Ok(Reply::text(match wanted.is_empty() {
            true => say::no_own_notes(l),
            false => say::no_own_notes_about(l, &wanted.join(" ")),
        }));
    }
    Ok(shown(mind, l, found))
}

fn is_note(word: &str) -> bool {
    !word.is_ascii()
        && (NOTES.iter().any(|n| word.contains(n)) || TASK_OTHER.iter().any(|t| word.contains(t)))
}

const TASK_OTHER: &[&str] = &[
    "எடுத்து",
    "காட்டு",
    "காண்பி",
    "என்",
    "எல்லா",
    "பற்றி",
    "கடந்த",
    "நாட்",
    "दिखा",
    "निकाल",
    "मेरे",
    "मेरी",
    "सभी",
    "सारे",
    "बारे",
    "पिछले",
    "दिन",
];

/// Blocks with all of the words, or else with any of them. A title that has
/// them brings all of its notes.
fn matching(all: Vec<Found>, wanted: &[String]) -> Vec<Found> {
    if wanted.is_empty() {
        return all;
    }
    let with = |every: bool| -> Vec<Found> {
        let fits = |text: &str| {
            let mut each = wanted.iter().map(|w| appears(w, text));
            if every {
                each.all(|yes| yes)
            } else {
                each.any(|yes| yes)
            }
        };
        let kept = all.iter().filter_map(|f| {
            let blocks: Vec<String> = match fits(&f.title) {
                true => f.blocks.clone(),
                false => f.blocks.iter().filter(|b| fits(b)).cloned().collect(),
            };
            (!blocks.is_empty()).then(|| Found {
                title: f.title.clone(),
                blocks,
                meeting_id: f.meeting_id.clone(),
                ..*f
            })
        });
        kept.collect()
    };
    let best = with(true);
    if best.is_empty() {
        with(false)
    } else {
        best
    }
}

fn shown(mind: &mut Mind, l: &str, mut found: Vec<Found>) -> Reply {
    found.sort_by_key(|f| std::cmp::Reverse(f.at_ms));
    let total = found.len();
    let mut text = String::new();
    let mut sources: Vec<AssistantSource> = vec![];
    let mut count = 0;
    for f in &found {
        if text.chars().count() > ALL {
            break;
        }
        count += 1;
        let title = match plain(&f.title) {
            title if title.is_empty() => say::quick_note(l),
            title => title.replace(['*', '[', ']'], ""),
        };
        let mark = match &f.meeting_id {
            Some(id) => {
                mind.reads([id.as_str()]);
                let number = sources.len() as u32 + 1;
                sources.push(AssistantSource {
                    number,
                    meeting_id: id.clone(),
                    meeting_title: f.title.clone(),
                    part: MeetingPart::Notes,
                    segment_id: None,
                    start_ms: None,
                    speaker: None,
                    excerpt: excerpt(&f.blocks[0]),
                });
                format!(" [{number}]")
            }
            None => format!(", {}", say::quick_note(l)),
        };
        text.push_str(&format!("\n\n**{title}** ({}){mark}\n", day(f.at_ms)));
        for block in &f.blocks {
            let line = without_numbers(&cut(block, BLOCK));
            let line = line.trim_start_matches(['#', '-', '*', '>', ' ']);
            text.push_str(&format!("\n- {line}"));
        }
    }
    let mut text = format!("{}{text}", say::notes_found(l, total));
    if count < total {
        text.push_str(&format!("\n\n{}", say::more_notes(l, total - count)));
    }
    Reply {
        text,
        sources,
        changes: vec![],
    }
}
