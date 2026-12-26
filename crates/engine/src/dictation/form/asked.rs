//! The sign of a question that never came. A live voice sends the end of a
//! sentence together with the next word, and after the last one there is
//! none: "can we connect" is then written without its "?". Only where the
//! last words can be nothing but a question.

use super::{core, ends_clause, sentences};

/// Before the person asked: "can we", "is it".
#[rustfmt::skip]
const ASK: &[&str] = &[
    "can", "could", "will", "would", "shall", "should", "do", "does", "did", "is", "are", "am",
    "was", "were", "have", "has", "can't", "couldn't", "won't", "wouldn't", "shouldn't", "don't",
    "doesn't", "didn't", "isn't", "aren't", "wasn't", "weren't", "haven't", "hasn't",
];
const PEOPLE: &[&str] = &["i", "we", "you", "he", "she", "they"];
const THINGS: &[&str] = &["it", "this", "that", "these", "those", "there"];
/// "Do it" and "have this ready" are orders. "Should you need help" and "were
/// it not for her" are conditions.
const ORDERS: &[&str] = &["do", "don't", "have", "should", "were"];
const WHAT: &[&str] = &["what", "when", "where", "why", "how", "who", "which"];
/// After "what is" they begin what is asked about: "what is done is done"
/// asks nothing.
#[rustfmt::skip]
const NAMED: &[&str] = &[
    "the", "a", "an", "my", "your", "our", "his", "her", "their", "its", "i", "we", "you", "he",
    "she", "they", "it", "this", "that", "these", "those", "there",
];
/// Said before a question without being a part of it.
#[rustfmt::skip]
const FIRST: &[&str] = &[
    "and", "but", "so", "or", "then", "also", "ok", "okay", "well", "now", "please", "hey",
];

pub fn signed(mut words: Vec<String>) -> Vec<String> {
    let open = |w: &String| w.ends_with(|c: char| c.is_alphanumeric());
    if !words.last().is_some_and(open) {
        return words;
    }
    let from = sentences(&words)
        .last()
        .map_or(0, |s| words.len() - s.len());
    let last = &words[from..];
    // What stands after the last pause.
    let clause = last
        .iter()
        .rposition(|w| ends_clause(w))
        .map_or(0, |at| at + 1);
    if is_asked(&last[clause..]) {
        if let Some(end) = words.last_mut() {
            end.push('?');
        }
    }
    words
}

fn is_asked(clause: &[String]) -> bool {
    let from = clause
        .iter()
        .take_while(|w| FIRST.contains(&&*plain(w)))
        .count();
    let word = |at: usize| clause.get(from + at).map(|w| plain(w)).unwrap_or_default();
    let is = |at: usize, all: &[&str]| all.contains(&&*word(at));
    let orders = is(0, ORDERS) && (is(1, THINGS) || word(0) == "should" && word(1) == "you");
    let turned = is(0, ASK) && (is(1, PEOPLE) || is(1, THINGS)) && !orders;
    turned || is(0, WHAT) && is(1, ASK) && is(2, NAMED)
}

/// As [`core`], with the apostrophe most engines write.
fn plain(word: &str) -> String {
    core(word).replace('’', "'")
}
