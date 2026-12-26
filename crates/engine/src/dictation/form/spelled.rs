//! A word and then its letters: "Shriram, S H R E E R A M" is written as
//! "Shreeram", and "AGUI, I mean A G hyphen U I" as "AG-UI". Only where the
//! letters spell the word before them, or nearly: letters said for any other
//! reason stay.

use super::corrected::TAKEN_BACK;
use super::{core, is_sentence_end};

const SIGNS: [char; 6] = ['.', ',', '!', '?', ';', ':'];

/// Fewer are said for other reasons: "plan A B".
const FEWEST: usize = 3;
const HYPHEN: &[&str] = &["hyphen", "dash"];
/// Said between the word and its letters.
const SPELLS: &[&[&str]] = &[&["spelled"], &["spelt"], &["that's"], &["that", "is"]];

/// What the letters at the beginning of `rest` spell, and how many words they
/// are. None unless they spell the last word of `out`, which they replace.
pub fn spelled(out: &mut Vec<String>, rest: &[String]) -> Option<usize> {
    let word = out.last()?;
    let begins = |said: &&&[&str]| {
        said.len() < rest.len() && said.iter().zip(rest).all(|(a, b)| *a == plain(b))
    };
    let said = TAKEN_BACK.iter().chain(SPELLS).find(begins);
    let from = said.map_or(0, |said| said.len());
    let old = bare(&core(word));
    let runs = runs(&rest[from..]);
    let same = runs
        .iter()
        .rfind(|run| bare(&run.letters.to_lowercase()) == old);
    // Up to the end of the sentence: "I" may begin the next one.
    let whole = runs
        .iter()
        .position(|run| run.ends)
        .or(runs.len().checked_sub(1));
    let is_near = |run: &&Run| is_near(&old, &bare(&run.letters.to_lowercase()));
    // Or one less, where the next words go on with "I" or "a".
    let goes_on = |at: &usize| !runs[*at].ends && runs[*at].letters.ends_with(['I', 'A']);
    let less = whole
        .filter(goes_on)
        .and_then(|at| runs.get(at.checked_sub(1)?));
    let whole = whole.and_then(|at| runs.get(at));
    let near = whole.filter(is_near).or(less.filter(is_near));
    let run = same.or(near).filter(|run| run.count >= FEWEST)?;
    let last = &rest[from + run.length - 1];
    let sign = &last[last.trim_end_matches(SIGNS).len()..];
    let shown = word.trim_end_matches(SIGNS);
    let written = if same.is_some() && !run.letters.contains('-') {
        // It was right, and keeps its capitals.
        shown.to_owned()
    } else {
        cased(&run.letters, shown)
    };
    let length = from + run.length;
    out.pop();
    out.push(format!("{written}{sign}"));
    Some(length)
}

fn bare(text: &str) -> String {
    text.chars().filter(|c| *c != '-').collect()
}

/// Letters said one by one, up to here.
struct Run {
    /// With a hyphen where one was said.
    letters: String,
    count: usize,
    /// How many words it took.
    length: usize,
    /// A sentence ends with it.
    ends: bool,
}

/// One for each place where the letters may end.
fn runs(words: &[String]) -> Vec<Run> {
    let mut out: Vec<Run> = vec![];
    let mut letters = String::new();
    let mut count = 0;
    for (at, word) in words.iter().enumerate() {
        let bare = plain(word);
        let is_letter = |p: &&str| p.len() == 1 && p.chars().all(|c| c.is_ascii_alphabetic());
        // "A-G-U-I" and "A.G.U.I." are written as one word.
        let parts: Vec<&str> = bare.split(['-', '.']).filter(|p| !p.is_empty()).collect();
        if HYPHEN.contains(&&*bare) && count > 0 {
            letters.push('-');
            continue;
        }
        if parts.is_empty() || !parts.iter().all(is_letter) {
            break;
        }
        parts
            .iter()
            .for_each(|p| letters.push_str(&p.to_uppercase()));
        count += parts.len();
        out.push(Run {
            letters: letters.clone(),
            count,
            length: at + 1,
            ends: is_sentence_end(word),
        });
    }
    out
}

/// With the capitals of the word it stands for.
fn cased(letters: &str, word: &str) -> String {
    let upper = |c: char| c.is_uppercase();
    let mut all = word.chars().filter(|c| c.is_alphabetic());
    if all.clone().count() > 1 && all.all(upper) {
        return letters.to_owned();
    }
    let lower = letters.to_lowercase();
    if word.starts_with(upper) {
        super::capital(&lower)
    } else {
        lower
    }
}

/// Another spelling of the same word: one letter of four may differ, two of
/// seven, and the first one never.
pub fn is_near(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let shorter = a.len().min(b.len());
    let letters = |w: &[char]| w.iter().all(|c| c.is_alphabetic());
    if shorter < 4 || a[0] != b[0] || !letters(&a) || !letters(&b) {
        return false;
    }
    distance(&a, &b) <= if shorter >= 7 { 2 } else { 1 }
}

/// How many letters have to be changed, added or left out.
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut before = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let change = before + usize::from(x != y);
            before = row[j + 1];
            row[j + 1] = change.min(row[j] + 1).min(before + 1);
        }
    }
    row[b.len()]
}

/// As [`core`], with the apostrophe most engines write.
fn plain(word: &str) -> String {
    core(word).replace('’', "'")
}
