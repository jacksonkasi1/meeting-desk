//! Several things named after they were announced: "I need three things: milk,
//! bread and eggs". The number has to be right, or a colon has to stand there.

use super::lists::in_lines;
use super::{core, is_sentence_end, sentences};

const THINGS: &[&str] = &[
    "things",
    "items",
    "points",
    "tasks",
    "topics",
    "steps",
    "reasons",
    "questions",
    "problems",
    "issues",
    "changes",
    "ideas",
    "goals",
    "options",
    "products",
];
const NUMBERS: &[&str] = &[
    "three", "four", "five", "six", "seven", "eight", "nine", "ten",
];
const FEW: &[&str] = &["some", "several", "few", "following", "these"];
/// What begins like this goes on with a sentence and names nothing.
const GOES_ON: &[&str] = &[
    "and",
    "but",
    "so",
    "because",
    "which",
    "who",
    "that",
    "then",
    "when",
    "where",
    "if",
    "while",
    "or",
    "as",
    "although",
    "including",
    "except",
];
const SOMEBODY: &[&str] = &[
    "i", "we", "you", "he", "she", "it", "they", "there", "this", "these", "those", "i'm", "it's",
];
/// Longer ones are told, not named.
const LONGEST: usize = 8;
/// Of one that is a sentence by itself, such as "Milk."
const SHORT: usize = 3;
const FEWEST: usize = 3;
const MOST: usize = 12;

/// How many things are announced here, if it says so. None if nothing is.
fn announced(clause: &[String]) -> Option<Option<usize>> {
    let is = |at: usize, all: &[&str]| all.contains(&&*core(&clause[at]));
    let mut end = clause.len();
    if end > 1 && is(end - 1, &["today", "tomorrow", "now"]) {
        end -= 1;
        end -= usize::from(end > 1 && is(end - 1, &["for"]));
    }
    // "Three things to do".
    if end > 2 && is(end - 2, &["to"]) && !is(end - 1, THINGS) {
        end -= 2;
    }
    let word = |back: usize| end.checked_sub(back).map(|at| core(&clause[at]));
    let last = word(1)?;
    if last == "following" {
        return Some(None);
    }
    if !THINGS.contains(&&*last) {
        return None;
    }
    // "Three things", and "three important things".
    [word(2), word(3)].into_iter().flatten().find_map(|w| {
        let spelled = NUMBERS.iter().position(|n| *n == w).map(|n| n + FEWEST);
        let number = spelled.or_else(|| w.parse().ok());
        match number {
            Some(n) if (FEWEST..=MOST).contains(&n) => Some(Some(n)),
            _ => FEW.contains(&&*w).then_some(None),
        }
    })
}

pub fn listed(words: &[String]) -> Option<String> {
    let mut before = 0;
    let all = sentences(words);
    for (n, sentence) in all.iter().enumerate() {
        let end = before + sentence.len();
        if let Some((from, count)) = announcement(sentence) {
            let intro = words[..before + from].join(" ");
            let rest = &sentence[from..];
            // Only a colon says that things follow whose number is unknown.
            let colon = words[before + from - 1].ends_with(':');
            let (points, used) = if !rest.is_empty() {
                (within(rest, count, colon)?, end)
            } else {
                let count = count?;
                let next = all.get(n + 1)?;
                match within(next, Some(count), false) {
                    Some(points) => (points, end + next.len()),
                    None => {
                        let named = all.get(n + 1..=n + count)?;
                        let used: usize = named.iter().map(|s| s.len()).sum();
                        (alone(named)?, end + used)
                    }
                }
            };
            let list = in_lines(&intro, &points, count.is_some())?;
            let after = words[used..].join(" ");
            return Some(if after.is_empty() {
                list
            } else {
                format!("{list}\n\n{after}")
            });
        }
        before = end;
    }
    None
}

/// Where the things begin, and how many there should be.
fn announcement(sentence: &[String]) -> Option<(usize, Option<usize>)> {
    let ends = |w: &String| w.ends_with([',', ':', '.']);
    let at = sentence.iter().position(ends)? + 1;
    let count = announced(&sentence[..at])?;
    let last = &sentence[at - 1];
    (count.is_some() || last.ends_with(':')).then_some((at, count))
}

fn within(words: &[String], count: Option<usize>, colon: bool) -> Option<Vec<String>> {
    if words.last()?.ends_with(['?', '!']) {
        return None;
    }
    let mut parts: Vec<&[String]> = words.split_inclusive(|w| w.ends_with([',', ';'])).collect();
    let is_and = |w: &String| core(w) == "and";
    let last = parts.pop()?;
    let ands: Vec<_> = (0..last.len()).filter(|at| is_and(&last[*at])).collect();
    let missing = count.map(|n| n.checked_sub(parts.len() + 1));
    match (&ands[..], missing) {
        ([0, ..], None | Some(Some(0))) => parts.push(&last[1..]),
        ([], None | Some(Some(0))) => parts.push(last),
        // "Bread and eggs" are two, unless the number says otherwise.
        ([at], None | Some(Some(1))) if *at > 0 => {
            parts.push(&last[..*at]);
            parts.push(&last[*at + 1..]);
        }
        _ => return None,
    }
    let (_, earlier) = parts.split_last()?;
    let begins = |p: &&[String], with: &[&str]| p.first().is_none_or(|w| with.contains(&&*core(w)));
    let doubtful = parts
        .iter()
        .any(|p| p.len() > LONGEST || begins(p, GOES_ON) || !colon && begins(p, SOMEBODY));
    let joined = earlier.iter().any(|p| p.iter().any(is_and));
    if doubtful || joined || !(FEWEST..=MOST).contains(&parts.len()) {
        return None;
    }
    Some(parts.into_iter().map(name).collect())
}

/// Each one a sentence by itself: "Milk. Bread. And eggs."
fn alone(named: &[&[String]]) -> Option<Vec<String>> {
    let mut points = vec![];
    for (n, words) in named.iter().enumerate() {
        let joins = n > 0 && core(&words[0]) == "and";
        let words = &words[usize::from(joins)..];
        let first = core(words.first()?);
        let is_name = words.len() <= SHORT
            && !words.last()?.ends_with(['?', '!'])
            && !GOES_ON.contains(&&*first)
            && !SOMEBODY.contains(&&*first);
        points.push(is_name.then(|| name(words))?);
    }
    Some(points)
}

/// As a point of a list, where a name needs no full stop.
fn name(words: &[String]) -> String {
    let text = words.join(" ");
    let one = words.iter().filter(|w| is_sentence_end(w)).count() == 1;
    let text = if one {
        text.strip_suffix('.').unwrap_or(&text)
    } else {
        &text
    };
    text.trim_end_matches([',', ';']).to_owned()
}
