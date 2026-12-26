//! Gives dictated words the form a person would have typed: no "uh", numbers
//! in digits, and a list where they counted points, named several things or
//! said one task after another. Plain rules without a model, so it takes no
//! time and does the same every time. Where they are in doubt, the words stay
//! as they were spoken.

mod asked;
mod corrected;
mod lists;
mod named;
mod numbers;
mod points;
mod questions;
mod spelled;
pub(crate) mod symbols;
mod tasks;

pub(crate) use corrected::takes_back;
pub(crate) use points::are_points;

/// Words that tell English from what else is written in Latin letters: "um" is
/// a word in German and Portuguese.
const ENGLISH: &[&str] = &[
    "the", "is", "and", "have", "you", "we", "to", "of", "my", "this", "that", "it", "are", "with",
    "let's",
];
/// Said twice by mistake. Only words that nobody doubles on purpose: "had had",
/// "very very", "long long" and "bye bye" can be meant, and so can a name.
#[rustfmt::skip]
const TWICE: &[&str] = &[
    "the", "a", "an", "to", "i", "we", "you", "is", "and", "of", "in", "for", "my", "it",
    "at", "by", "from", "with", "into", "about", "or", "but", "if", "are", "am", "be", "been",
    "have", "will", "would", "should", "could", "can", "must", "our", "your", "their", "they",
    "he", "she", "this", "these", "those", "some", "any", "other", "also", "because", "when",
    "need", "want", "get", "make", "take", "send", "give", "finish", "complete",
    "extra", "project", "meeting", "report", "task", "email", "file", "team", "client",
    "today", "tomorrow", "yesterday",
];

pub fn formed(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let english = words.iter().any(|w| ENGLISH.contains(&&*core(w)));
    let mut words = without_hesitation(&words, english);
    if english {
        words = asked::signed(corrected::corrected(numbers::in_digits(&words)));
    }
    lists::laid_out(&words)
}

/// A word without the signs around it, in small letters.
fn core(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric() && !is_mark(c))
        .to_lowercase()
}

/// Vowel signs of Indian scripts are no letters to Rust, but belong to a word.
fn is_mark(c: char) -> bool {
    ('\u{900}'..='\u{D7F}').contains(&c) && !matches!(c, '।' | '॥')
}

/// Said twice also with a pause between. "What it is, is" can be meant.
const HALTING: &[&str] = &["the", "a", "i", "we", "my", "and", "extra"];

/// Words with a full stop that ends no sentence.
const SHORTENED: &[&str] = &["mr", "mrs", "ms", "dr", "prof", "st", "vs", "e.g", "i.e"];

/// These end one unless it goes on in small letters.
const HOURS: &[&str] = &["a.m", "p.m", "etc", "no"];

/// The sentences, each with its end.
fn sentences(words: &[String]) -> Vec<&[String]> {
    let mut out = vec![];
    let mut from = 0;
    for (at, word) in words.iter().enumerate() {
        let goes_on = || {
            let small = |w: &String| w.chars().next().is_some_and(char::is_lowercase);
            let bare = core(word);
            let initial = bare.chars().count() == 1 && bare != "i";
            word.ends_with('.')
                && (SHORTENED.contains(&&*bare)
                    || initial
                    || HOURS.contains(&&*bare) && words.get(at + 1).is_some_and(small))
        };
        if at + 1 == words.len() || is_sentence_end(word) && !goes_on() {
            out.push(&words[from..=at]);
            from = at + 1;
        }
    }
    out
}

fn is_sentence_end(word: &str) -> bool {
    word.ends_with(['.', '!', '?', '।'])
}

fn ends_clause(word: &str) -> bool {
    is_sentence_end(word) || word.ends_with([',', ';', ':'])
}

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

fn without_hesitation(words: &[&str], english: bool) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    // The word left out began a sentence.
    let mut begins = false;
    for (at, word) in words.iter().enumerate() {
        let bare = core(word);
        if matches!(&*bare, "uh" | "uhm" | "umm") || english && bare == "um" {
            begins |= out.last().is_none_or(|w| is_sentence_end(w));
            // The end of a sentence stays one.
            if let Some(last) = out.last_mut().filter(|w| !ends_clause(w)) {
                if is_sentence_end(word) {
                    last.push_str(&word[word.len() - 1..]);
                }
            }
            continue;
        }
        // "A A R O N" is spelled, not said twice.
        let is_letter = |w: &str| core(w).chars().count() == 1;
        let spelled = is_letter(word)
            && (words.get(at + 1).is_some_and(|w| is_letter(w))
                || out.len() > 1 && is_letter(&out[out.len() - 2]));
        let twice = english
            && !spelled
            && out.last().is_some_and(|w| {
                let halting = w.ends_with(',') && HALTING.contains(&&*bare);
                core(w) == bare && (halting || !ends_clause(w) && TWICE.contains(&&*bare))
            });
        if twice {
            // The second one may carry a sign.
            if let Some(last) = out.last_mut() {
                last.truncate(last.trim_end_matches(',').len());
                last.push_str(word.trim_start_matches(|c: char| c.is_alphanumeric()));
            }
            continue;
        }
        out.push(if begins {
            capital(word)
        } else {
            (*word).into()
        });
        begins = false;
    }
    out
}

#[cfg(test)]
mod tests;
