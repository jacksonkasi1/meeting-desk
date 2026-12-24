//! "Twenty five" as "25". Small numbers stay words, as they are usually
//! written, and so does everything that is not clearly one number, such as a
//! year said as "twenty twenty six".

use super::{core, ends_clause};

const ONES: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];
const TEENS: &[&str] = &[
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: &[&str] = &[
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
/// They stay words, with digits before them.
const UNITS: &[&str] = &[
    "percent", "lakh", "lakhs", "crore", "crores", "million", "billion",
];

fn place(word: &str, all: &[&str]) -> Option<u64> {
    all.iter().position(|w| *w == word).map(|at| at as u64)
}

/// Below 100: the value and whether one more word may follow, as in "twenty".
fn small(word: &str) -> Option<(u64, bool)> {
    if let Some(n) = place(word, ONES) {
        return Some((n + 1, false));
    }
    if let Some(n) = place(word, TEENS) {
        return Some((n + 10, false));
    }
    if let Some(n) = place(word, TENS) {
        return Some(((n + 2) * 10, true));
    }
    let (tens, ones) = word.split_once('-')?;
    Some((
        (place(tens, TENS)? + 2) * 10 + place(ones, ONES)? + 1,
        false,
    ))
}

fn is_number(word: &str) -> bool {
    small(word).is_some() || matches!(word, "hundred" | "thousand")
}

/// The number that begins these words, and how many of them it takes.
fn read(words: &[String]) -> Option<(u64, usize)> {
    let mut at = 0;
    // Whether the word before ended a clause, and with it the number.
    let next = |at: usize| {
        let open = at == 0 || words.get(at - 1).is_some_and(|w| !ends_clause(w));
        words.get(at).filter(|_| open).map(|w| core(w))
    };
    let below_hundred = |at: &mut usize| -> Option<u64> {
        let (mut value, more) = small(&next(*at)?)?;
        *at += 1;
        if more {
            if let Some(one) = next(*at).and_then(|w| place(&w, ONES)) {
                value += one + 1;
                *at += 1;
            }
        }
        Some(value)
    };
    // "And" belongs to it only between a hundred and a smaller number.
    let after_and = |at: usize| {
        let and = next(at).is_some_and(|w| w == "and");
        let then = next(at + 1).is_some_and(|w| small(&w).is_some());
        usize::from(and && then)
    };
    let below_thousand = |at: &mut usize| -> Option<u64> {
        let mut value = below_hundred(at)?;
        if value < 10 && next(*at).is_some_and(|w| w == "hundred") {
            *at += 1;
            value *= 100;
            let mut rest = *at + after_and(*at);
            if let Some(more) = below_hundred(&mut rest) {
                value += more;
                *at = rest;
            }
        }
        Some(value)
    };
    let mut value = below_thousand(&mut at)?;
    if next(at).is_some_and(|w| w == "thousand") {
        at += 1;
        value *= 1000;
        let mut rest = at + after_and(at);
        if let Some(more) = below_thousand(&mut rest) {
            value += more;
            at = rest;
        }
    }
    Some((value, at))
}

pub fn in_digits(words: &[String]) -> Vec<String> {
    let mut out = vec![];
    let mut at = 0;
    while at < words.len() {
        let Some((value, length)) = read(&words[at..]) else {
            out.push(words[at].clone());
            at += 1;
            continue;
        };
        let last = &words[at + length - 1];
        let next = words.get(at + length).filter(|_| !ends_clause(last));
        let next = next.map(|w| core(w)).unwrap_or_default();
        if is_number(&next) {
            // Two numbers in a row are a year, a telephone number or a saying.
            while words.get(at).is_some_and(|w| is_number(&core(w))) {
                out.push(words[at].clone());
                at += 1;
            }
            continue;
        }
        if value < 10 && !UNITS.contains(&&*next) {
            out.extend_from_slice(&words[at..at + length]);
        } else {
            let first = &words[at];
            let before = first.find(char::is_alphanumeric).unwrap_or(0);
            let after = last.trim_end_matches(|c: char| !c.is_alphanumeric()).len();
            out.push(format!("{}{value}{}", &first[..before], &last[after..]));
        }
        at += length;
    }
    out
}
