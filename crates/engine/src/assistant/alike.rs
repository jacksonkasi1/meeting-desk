//! Names that are written otherwise in the meetings than in the question:
//! "Vshani" for "Varshini". Speech models and people spell names as they hear
//! them, so this is decided here and not left to a model.

use super::request::{words, Request};
use super::{chat, Question};
use crate::learn::{known, sound};
use md_store::Store;
use md_types::Result;
use std::collections::HashMap;

/// Letters of the shortest name that is compared. Shorter ones are close to
/// too many others.
const SHORTEST: usize = 4;
/// Spellings that are offered for one name.
const MOST: usize = 3;
/// How much further than the closest one the others may be.
const NEARBY: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alike {
    /// As the person wrote it, in lower case.
    pub asked: String,
    /// As it stands in the meetings, closest first.
    pub said: Vec<String>,
    /// Nobody said it as it was asked.
    pub missing: bool,
}

/// What a word looks like in the transcripts.
#[derive(Default)]
struct Seen {
    spelling: String,
    capital: u32,
    times: u32,
}

/// Similar names for those in `texts` that nobody said in these meetings.
/// With `closer`, also for those that were said.
pub fn find(
    store: &Store,
    meetings: &[String],
    texts: &[&str],
    closer: bool,
) -> Result<Vec<Alike>> {
    let mut asked: Vec<String> = vec![];
    for word in texts.iter().flat_map(|t| words(t)) {
        if can_be_name(&word) && !chat::is_empty_word(&word) && !asked.contains(&word) {
            asked.push(word);
        }
    }
    let asked = known::unknown(asked);
    if asked.is_empty() || meetings.is_empty() {
        return Ok(vec![]);
    }
    let seen = names_in(store, meetings)?;
    let mut found = vec![];
    for asked in asked {
        // Beginnings count as said, like in the search for words.
        let missing = !seen.keys().any(|w| w.starts_with(&asked));
        if !missing && !closer {
            continue;
        }
        let said = closest(&asked, &seen);
        if !said.is_empty() {
            found.push(Alike {
                asked,
                said,
                missing,
            });
        }
    }
    Ok(found)
}

fn can_be_name(word: &str) -> bool {
    word.len() >= SHORTEST && word.bytes().all(|b| b.is_ascii_alphabetic())
}

fn names_in(store: &Store, meetings: &[String]) -> Result<HashMap<String, Seen>> {
    let mut seen: HashMap<String, Seen> = HashMap::new();
    let mut add = |text: &str| {
        for word in text.split(|c: char| !c.is_alphanumeric()) {
            if !can_be_name(word) {
                continue;
            }
            let entry = seen.entry(word.to_lowercase()).or_default();
            entry.times += 1;
            if word.starts_with(|c: char| c.is_ascii_uppercase()) {
                entry.capital += 1;
                if entry.spelling.is_empty() {
                    entry.spelling = word.to_owned();
                }
            }
        }
    };
    store.each_passage(meetings, &mut add)?;
    for (_, name) in store.speakers_in(meetings)? {
        add(&name);
    }
    Ok(seen)
}

fn closest(asked: &str, seen: &HashMap<String, Seen>) -> Vec<String> {
    let mut near: Vec<(usize, &str, &Seen)> = seen
        .iter()
        // Names are written with a capital letter, most of the time.
        .filter(|(word, s)| *word != asked && s.capital * 2 >= s.times)
        .filter_map(|(word, s)| Some((sound::apart(asked, word)?, word.as_str(), s)))
        .collect();
    near.sort_by(|a, b| (a.0, b.2.times, a.1).cmp(&(b.0, a.2.times, b.1)));
    // Ordinary words also begin sentences.
    let names = known::unknown(near.iter().map(|n| n.1.to_owned()).collect());
    near.retain(|n| names.iter().any(|w| w == n.1));
    let Some(best) = near.first().map(|n| n.0) else {
        return vec![];
    };
    near.iter()
        .filter(|n| n.0 <= best + NEARBY)
        .take(MOST)
        .map(|n| n.2.spelling.clone())
        .collect()
}

impl Question {
    /// `text` with the names as they stand in the meetings, for whoever
    /// searches or reads them.
    pub fn as_said(&self, text: &str) -> String {
        if self.names.is_empty() {
            return text.to_owned();
        }
        let mut out = String::with_capacity(text.len());
        let mut word = String::new();
        for c in text.chars().chain([' ']) {
            if c.is_alphanumeric() {
                word.push(c);
                continue;
            }
            let lower = word.to_lowercase();
            match self.names.iter().find(|n| n.asked == lower) {
                Some(name) if name.missing => out.push_str(&name.said.join(" or ")),
                Some(name) => out.push_str(&format!("{word} or {}", name.said.join(" or "))),
                None => out.push_str(&word),
            }
            word.clear();
            out.push(c);
        }
        out.pop();
        out
    }

    /// The names this request itself gives, not one before it.
    pub fn names_now(&self) -> impl Iterator<Item = &Alike> {
        let closer = self.closer.as_ref();
        let gives = move |r: &Request, name: &Alike| r.words().any(|w| w == name.asked);
        self.names
            .iter()
            .filter(move |n| gives(&self.request, n) || closer.is_some_and(|r| gives(r, n)))
    }
}
