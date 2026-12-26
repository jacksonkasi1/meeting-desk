//! Several questions asked one after another: "I have a few questions. What
//! changed on the dashboard? Can I connect my mail now? Who tests the app?"
//! Each becomes a point, with what was said before them as the first line. A
//! question that only goes on with the one before stays with it. Where the
//! person named what a question is about, that stands before it.

use super::lists::in_lines;
use super::{capital, core, sentences};

const FEWEST: usize = 3;
/// More than this before the questions is a text of its own.
const LONGEST_OPENING: usize = 30;
/// Shorter ones ask about what was just said: "Since when?"
const SHORTEST: usize = 3;
/// Fewer words are a few quick questions, which read well in one line.
const LONG: usize = 24;
/// Go on with the question before.
const GOES_ON: &[&[&str]] = &[&["or"], &["if", "so"], &["if", "not"], &["if", "yes"]];
/// What they stand for was named in the question before.
#[rustfmt::skip]
const REFERS: &[&str] = &[
    "it", "its", "it's", "they", "them", "their", "that", "those", "he", "she", "him", "her",
];
/// Where a reference is looked for: later it may be to the question itself.
const BEGINNING: usize = 4;
/// "About the dashboard, what changed?" names what is asked about.
const ABOUT: &[&[&str]] = &[
    &["about"],
    &["regarding"],
    &["as", "for"],
    &["coming", "to"],
];
const LONGEST_NAME: usize = 4;

pub fn listed(words: &[String]) -> Option<String> {
    let all = sentences(words);
    let asks = |s: &&&[String]| s.last().is_some_and(|w| w.ends_with('?'));
    // The longest run of questions.
    let (mut from, mut to) = (0, 0);
    let mut at = 0;
    while at < all.len() {
        let length = all[at..].iter().take_while(asks).count();
        if length > to - from {
            (from, to) = (at, at + length);
        }
        at += length.max(1);
    }
    let mut points: Vec<Vec<&[String]>> = vec![];
    for question in &all[from..to] {
        match points.last_mut().filter(|_| goes_on(question)) {
            Some(point) => point.push(question),
            None => points.push(vec![question]),
        }
    }
    let long = all[from..to].concat().len() >= LONG;
    let opening = all[..from].concat();
    // Questions in the middle of much else are a part of what is told.
    let around = from + all.len() - to;
    let few = points.len() < FEWEST || !long;
    if few || around > points.len() || opening.len() > LONGEST_OPENING {
        return None;
    }
    let points: Vec<String> = points.iter().map(|p| point(p)).collect();
    let list = in_lines(&opening.join(" "), &points, false)?;
    let after = all[to..].concat().join(" ");
    Some(if after.is_empty() {
        list
    } else {
        format!("{list}\n\n{after}")
    })
}

fn begins(words: &[String], with: &[&str]) -> bool {
    words.len() > with.len() && words.iter().zip(with).all(|(w, k)| core(w) == *k)
}

fn goes_on(question: &[String]) -> bool {
    let refers = |w: &String| REFERS.contains(&&*core(w).replace('’', "'"));
    question.len() < SHORTEST
        || GOES_ON.iter().any(|with| begins(question, with))
        || question.iter().take(BEGINNING).any(refers)
}

/// The questions of one point, after what they are about.
fn point(questions: &[&[String]]) -> String {
    let first = questions[0];
    // "And" only joined it to the question before.
    let first = &first[usize::from(begins(first, &["and"]))..];
    let (name, first) = named(first).unwrap_or((String::new(), first));
    let rest = questions[1..].iter().flat_map(|q| q.iter());
    let mut asked: Vec<String> = first.iter().chain(rest).cloned().collect();
    if name.is_empty() {
        return asked.join(" ");
    }
    asked[0] = capital(&asked[0]);
    format!("{}: {}", capital(&name), asked.join(" "))
}

/// What a question is about, if it says so first, and the question itself.
fn named(question: &[String]) -> Option<(String, &[String])> {
    let about = ABOUT.iter().find(|with| begins(question, with))?;
    let from = about.len();
    let end = question[from..].iter().position(|w| w.ends_with(','))?;
    let name = &question[from..=from + end];
    let asked = &question[from + end + 1..];
    let whole = name[..end]
        .iter()
        .all(|w| !w.ends_with(['.', '!', '?', ';', ':']));
    if name.len() > LONGEST_NAME || asked.len() < 2 || !whole {
        return None;
    }
    let name = name.join(" ");
    Some((name.trim_end_matches(',').to_owned(), asked))
}
