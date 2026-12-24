//! What people say for things they would pick or type: "pizza emoji", "tag
//! Karthik", "tag main dot ts" and "run slash deploy". The same words also
//! stand in ordinary sentences, so in doubt they stay words.

mod command;
mod emoji;
mod tag;

use super::{core, ends_clause, is_sentence_end};

/// Line by line, once lists have been laid out: a sign has no letters, by
/// which a list would know its points.
pub fn written(text: &str) -> String {
    let one_line = !text.trim().contains('\n');
    let lines = text.split('\n').map(|line| {
        let (mark, words) = line.split_at(mark(line));
        format!("{mark}{}", in_line(words, one_line && mark.is_empty()))
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The length of "1. " or "- " before a point of a list.
fn mark(line: &str) -> usize {
    if line.starts_with("- ") {
        return 2;
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    match digits > 0 && line[digits..].starts_with(". ") {
        true => digits + 2,
        false => 0,
    }
}

/// `whole` if nothing else was dictated.
fn in_line(line: &str, whole: bool) -> String {
    let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
    if whole {
        if let Some(command) = command::alone(&words) {
            return command;
        }
    }
    let mut out: Vec<String> = vec![];
    let mut at = 0;
    while at < words.len() {
        let rest = &words[at..];
        if let Some(length) = emoji::said(&mut out, rest) {
            at += length;
        } else if let Some((sign, length)) =
            tag::said(&out, rest).or_else(|| command::asked_for(&out, rest, whole))
        {
            out.push(sign);
            at += length;
        } else {
            out.push(rest[0].clone());
            at += 1;
        }
    }
    out.join(" ")
}

fn is_among(word: &str, all: &[&str]) -> bool {
    all.contains(&&*core(word))
}

/// The signs after a word: "ts." has ".".
fn closing(word: &str) -> &str {
    &word[word.trim_end_matches(['.', ',', '!', '?', ';', ':']).len()..]
}

fn bare(word: &str) -> &str {
    &word[..word.len() - closing(word).len()]
}

/// Whether a rewritten text still has every tag, command and emoji.
pub fn are_kept(before: &str, after: &str) -> bool {
    // Some write an emoji without the sign that gives it colour.
    let plain = |text: &str| text.replace('\u{fe0f}', "");
    let after = plain(after);
    before
        .split_whitespace()
        .filter(|word| is_sign(word))
        .all(|word| after.contains(&plain(bare(word))))
}

fn is_sign(word: &str) -> bool {
    let word = bare(word);
    word.len() > 1 && word.starts_with(['@', '/']) || emojis::get(word).is_some()
}

/// Whether there is nothing in it that could be put better: only signs, or
/// one command.
pub fn is_finished(text: &str) -> bool {
    command::is_alone(text) || text.split_whitespace().all(is_sign)
}
