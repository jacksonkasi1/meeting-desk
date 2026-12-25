//! "Get my notes about the rent": the person's own words, just as they stand.
//! No model is asked, so nothing can be left out, changed or made up.

use super::chat::{cut, search_words};
use super::kind::{ADD, DRAFT, NOTES, POINTS, REMOVE, REWORD, SUMMARY};
use super::ranking::clearly_near;
use super::request::{appears, words, Request};
use super::scope::says_this;
use super::sources::{excerpt, without_numbers};
use super::{say, Mind, Question, Reply};
use crate::text::{day, plain};
use md_types::*;

/// Characters of one block, and of all of them.
const BLOCK: usize = 600;
const ALL: usize = 8000;
/// Pieces of notes that are shown when none has the words.
const MOST_CLOSE: usize = 3;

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
    /// The meeting a quick note was added to.
    added_to: Option<String>,
}

impl Found {
    fn with(&self, blocks: Vec<String>) -> Self {
        Self {
            title: self.title.clone(),
            blocks,
            meeting_id: self.meeting_id.clone(),
            added_to: self.added_to.clone(),
            at_ms: self.at_ms,
        }
    }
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
                added_to: None,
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
                added_to: note.meeting_id.clone(),
            });
        }
    }
    all.retain(|f| f.blocks.iter().any(|b| says_something(b)));

    let mut wanted: Vec<String> = search_words(q);
    // Only what this request says, not the one before.
    let said = words(&r.text);
    wanted.retain(|w| said.contains(w) && !TASK.contains(&w.as_str()) && !is_note(w));
    let found = matching(&all, &wanted);
    if found.is_empty() {
        let near = match wanted.is_empty() {
            true => vec![],
            false => close(mind, &wanted.join(" "), &all),
        };
        if !near.is_empty() {
            let heading = say::notes_close(l, &wanted.join(" "));
            return Ok(shown(mind, l, heading, near));
        }
        return Ok(Reply::text(match wanted.is_empty() {
            true => say::no_own_notes(l),
            false => say::no_own_notes_about(l, &wanted.join(" ")),
        }));
    }
    let heading = say::notes_found(l, found.len());
    Ok(shown(mind, l, heading, found))
}

fn says_something(block: &str) -> bool {
    block.chars().any(char::is_alphanumeric)
}

/// Notes of meetings that are about it in other words, or in another language.
/// Quick notes are not in the index.
fn close(mind: &mut Mind, wanted: &str, all: &[Found]) -> Vec<Found> {
    let ids: Vec<String> = all.iter().filter_map(|f| f.meeting_id.clone()).collect();
    let near = clearly_near(mind, wanted, &ids, MeetingPart::Notes, MOST_CLOSE);
    let some = all.iter().filter_map(|f| {
        let here = near
            .iter()
            .filter(|p| Some(&p.meeting_id) == f.meeting_id.as_ref());
        let mut numbers: Vec<usize> = here
            .flat_map(|p| p.passages.iter().filter_map(|n| n.parse().ok()))
            .collect();
        numbers.sort_unstable();
        let blocks = numbers.iter().filter_map(|n| f.blocks.get(*n));
        let blocks: Vec<String> = blocks.filter(|b| says_something(b)).cloned().collect();
        (!blocks.is_empty()).then(|| f.with(blocks))
    });
    some.collect()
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
fn matching(all: &[Found], wanted: &[String]) -> Vec<Found> {
    let telling = |f: &Found| -> Vec<String> {
        let blocks = f.blocks.iter().filter(|b| says_something(b));
        blocks.cloned().collect()
    };
    if wanted.is_empty() {
        return all.iter().map(|f| f.with(telling(f))).collect();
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
            let mut blocks = telling(f);
            if !fits(&f.title) {
                blocks.retain(|b| fits(b));
            }
            (!blocks.is_empty()).then(|| f.with(blocks))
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

fn shown(mind: &mut Mind, l: &str, heading: String, mut found: Vec<Found>) -> Reply {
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
        // So that the answer goes when that meeting does. Only for what is
        // shown: an answer does not go with a meeting it says nothing of.
        mind.reads(f.added_to.as_deref());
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
    let mut text = format!("{heading}{text}");
    if count < total {
        text.push_str(&format!("\n\n{}", say::more_notes(l, total - count)));
    }
    Reply {
        text,
        sources,
        changes: vec![],
    }
}
