//! Asks the same small question about every meeting of a list, some at a
//! time. The form of the answer has a place for each of them, so none is
//! forgotten and none can be made up.

use super::Mind;
use crate::text::{day, plain};
use md_store::LibraryEntry;
use md_types::*;
use serde_json::{Map, Value};

/// Meetings in one question. More would be answered carelessly.
const BATCH: usize = 20;
/// The same for a small model.
const BATCH_SMALL: usize = 8;
/// Characters of a title, and of what a meeting was about.
const SHOWN_TITLE: usize = 100;
const SHOWN_ABOUT: usize = 200;

pub struct Task<'a> {
    pub instructions: &'a str,
    /// Goes before the meetings: the request, and what else is needed.
    pub before: &'a str,
    /// GBNF for the value of one meeting, as rules of which the first is
    /// called `value`.
    pub value: String,
    pub tokens_each: u32,
}

/// One value for each meeting, in order. None where nothing usable came.
pub fn each<T: Clone>(
    mind: &mut Mind,
    task: &Task,
    entries: &[LibraryEntry],
    check: impl Fn(&Value, &LibraryEntry) -> Option<T>,
) -> Result<Vec<Option<T>>> {
    mind.reads(entries.iter().map(|e| e.meeting_id.as_str()));
    let fitting = mind.answer_tokens(3000) / task.tokens_each;
    let most = if mind.is_small() { BATCH_SMALL } else { BATCH };
    let batch = (fitting as usize).clamp(1, most);
    let mut out: Vec<Option<T>> = vec![];
    while out.len() < entries.len() {
        let start = out.len();
        let mut end = (start + batch).min(entries.len());
        loop {
            let part = &entries[start..end];
            let max_tokens = mind.answer_tokens(task.tokens_each * part.len() as u32 + 50);
            let room = mind.room(task.instructions, max_tokens)?;
            let text = format!("{}\n<meetings>\n{}\n</meetings>", task.before, list(part));
            if mind.count(&text)? > room && part.len() > 1 {
                end = start + part.len() / 2;
                continue;
            }
            let grammar = grammar(part.len(), &task.value);
            let found = mind.read(
                task.instructions,
                text,
                grammar,
                max_tokens,
                |found: Map<String, Value>| {
                    // A model without a grammar leaves out those it has
                    // nothing for. With most of them gone it lost its way.
                    let value = |(n, e): (usize, &LibraryEntry)| {
                        found.get(&n.to_string()).map(|v| check(v, e))
                    };
                    let values: Vec<_> = (1..).zip(part).map(value).collect();
                    let given = values.iter().flatten().count();
                    (given * 2 >= part.len())
                        .then(|| values.into_iter().map(Option::flatten).collect::<Vec<_>>())
                },
            )?;
            out.extend(found.unwrap_or_else(|| vec![None; part.len()]));
            break;
        }
    }
    Ok(out)
}

fn grammar(count: usize, value: &str) -> String {
    let fields: Vec<_> = (1..=count)
        .map(|n| format!("\"\\\"{n}\\\": \" value"))
        .collect();
    format!(
        "root ::= \"{{\" {} \"}}\"\n{value}\n",
        fields.join(" \", \" ")
    )
}

/// "number | date | folder | title | what it was about", one per line.
pub fn list(entries: &[LibraryEntry]) -> String {
    let short = |text: &str, most| {
        let text: String = plain(text).chars().take(most).collect();
        text.replace('|', "/")
    };
    let lines: Vec<_> = (1..)
        .zip(entries)
        .map(|(number, e)| {
            format!(
                "{number} | {} | {} | {} | {}",
                day(e.created_at_ms),
                short(e.folder.as_deref().unwrap_or("no folder"), SHOWN_TITLE),
                short(&e.title, SHOWN_TITLE),
                short(&e.about, SHOWN_ABOUT)
            )
        })
        .collect();
    lines.join("\n")
}
