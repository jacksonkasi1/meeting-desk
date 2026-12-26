//! "Monday, sorry, Tuesday" as "Tuesday". Only where one day, month, time or
//! number clearly takes the place of another, or a word is said again in
//! another spelling; the rest is left to a model.

use super::{core, ends_clause, spelled};

const DAYS: &[&str] = &[
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "today",
    "tonight",
    "tomorrow",
    "yesterday",
];
// "May" and "march" are also verbs.
const MONTHS: &[&str] = &[
    "january",
    "february",
    "april",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
const NUMBERS: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];
/// After a day or a month they only say more about it.
const GOES_ON: &[&str] = &[
    "at",
    "in",
    "by",
    "morning",
    "afternoon",
    "evening",
    "night",
    "next",
];
const HALVES: &[&str] = &["am", "pm", "a.m", "p.m", "o'clock", "o’clock"];
/// How people take a word back. The longest first.
pub(super) const TAKEN_BACK: &[&[&str]] = &[
    &["no", "wait"],
    &["no", "sorry"],
    &["oh", "sorry"],
    &["sorry", "no"],
    &["i", "mean"],
    &["i", "meant"],
    &["sorry"],
    &["no"],
];
/// "Not Monday, sorry, Tuesday" does not mean "not Tuesday".
const NOT: &[&str] = &[
    "not",
    "no",
    "never",
    "without",
    "except",
    "can't",
    "can’t",
    "cannot",
    "don't",
    "don’t",
    "won't",
    "won’t",
    "isn't",
    "isn’t",
    "doesn't",
    "doesn’t",
    "from",
    "between",
];

#[derive(PartialEq)]
enum Kind {
    Day,
    Month,
    Number,
}

fn kind(word: &str) -> Option<Kind> {
    let word = core(word);
    let is = |all: &[&str]| all.contains(&&*word);
    let digits = word.starts_with(|c: char| c.is_ascii_digit())
        && word
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ':' | '.' | ','));
    if is(DAYS) {
        Some(Kind::Day)
    } else if is(MONTHS) {
        Some(Kind::Month)
    } else {
        (digits || is(NUMBERS)).then_some(Kind::Number)
    }
}

pub fn corrected(words: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut at = 0;
    while at < words.len() {
        let rest = &words[at..];
        let taken = spelled::spelled(&mut out, rest).or_else(|| correction(&mut out, rest));
        if let Some(length) = taken {
            at += length;
        } else {
            out.push(words[at].clone());
            at += 1;
        }
    }
    out
}

/// Puts it into `out` and returns how many words it took.
fn correction(out: &mut Vec<String>, rest: &[String]) -> Option<usize> {
    // Without a pause it is no correction.
    let last = out.last().filter(|w| w.ends_with([',', '.']))?;
    let is_sentence = last.ends_with('.');
    let taken = TAKEN_BACK.iter().find(|taken| {
        taken.len() < rest.len() && taken.iter().zip(rest).all(|(a, b)| *a == core(b))
    })?;
    // "I said four. No, five of them" may be an answer.
    if is_sentence && **taken == ["no"] {
        return None;
    }
    let new = &rest[taken.len()];
    let half = usize::from(HALVES.contains(&&*core(last)));
    let old = out.len().checked_sub(1 + half)?;
    let Some(same) = kind(&out[old]).zip(kind(new)) else {
        return respelled(out, old, taken, &rest[taken.len()..]).map(|n| taken.len() + n);
    };
    if same.0 != same.1 {
        return None;
    }
    let before = &out[old.saturating_sub(4)..old];
    if before.iter().any(|w| NOT.contains(&&*core(w))) {
        return None;
    }
    let new_half = rest.get(taken.len() + 1);
    let new_half = new_half.filter(|w| !ends_clause(new) && HALVES.contains(&&*core(w)));
    let end = new_half.unwrap_or(new);
    let length = taken.len() + 1 + usize::from(new_half.is_some());
    // "Sorry, five people came" goes on with something else.
    let more = rest.get(length).filter(|_| !ends_clause(end));
    let is_date = kind(new)? != Kind::Number;
    if more.is_some_and(|w| !is_date || !GOES_ON.contains(&&*core(w))) {
        return None;
    }
    let halves = new_half.map(String::from).or_else(|| {
        let sign = new.trim_start_matches(|c: char| c.is_alphanumeric() || c == ':');
        (half == 1).then(|| format!("{}{sign}", last.trim_end_matches([',', '.'])))
    });
    let new = match (&halves, new_half) {
        // The sign went to "pm".
        (Some(_), None) => new
            .trim_end_matches([',', '.', '!', '?', ';', ':'])
            .to_owned(),
        _ => new.clone(),
    };
    out.truncate(old);
    out.push(new);
    out.extend(halves);
    Some(length)
}

/// "AGUI, I mean AG-UI": the same word in another spelling takes its place,
/// whatever follows. A word that only looks like it, such as a name heard
/// wrongly, only where nothing follows. Returns how many words of `rest`,
/// which begins with the new one, it took.
fn respelled(out: &mut Vec<String>, old: usize, taken: &[&str], rest: &[String]) -> Option<usize> {
    let new = rest.first()?;
    let letters = |w: &str| -> String { core(w).chars().filter(|c| c.is_alphanumeric()).collect() };
    let (a, b) = (letters(&out[old]), letters(new));
    let signs = ['.', ',', '!', '?', ';', ':'];
    // The same word again is said for weight: "no, no, no".
    let differs = out[old].trim_end_matches(signs) != new.trim_end_matches(signs);
    let same = a == b && a.chars().count() > 1 && differs;
    let last = ends_clause(new) || rest.len() == 1;
    if old + 1 != out.len() || !same && !(last && a != b && spelled::is_near(&a, &b)) {
        return None;
    }
    let mut from = old;
    let before = &out[old.saturating_sub(4)..old];
    if before.iter().any(|w| NOT.contains(&&*core(w))) {
        // "Not AGUI, I mean AG-UI" names the wrong spelling to put the right
        // one in its place. "It is not Jon, sorry, John" may mean either.
        let begins = old == 1 || old > 1 && ends_clause(&out[old - 2]);
        let rejects = same && taken[0] == "i" && core(&out[old - 1]) == "not" && begins;
        if !rejects {
            return None;
        }
        from = old - 1;
        // "AGUI, not AGUI, I mean AG-UI."
        let first = from.checked_sub(1).filter(|at| letters(&out[*at]) == a);
        from = first.filter(|at| out[*at].ends_with(',')).unwrap_or(from);
    }
    out.truncate(from);
    out.push(new.clone());
    Some(1)
}

/// Whether something may have been taken back, so that a name or a number may
/// rightly be missing afterwards.
pub fn takes_back(text: &str) -> bool {
    let words: Vec<String> = text.split_whitespace().map(core).collect();
    let said = |taken: &[&str]| words.windows(taken.len()).any(|w| w == taken);
    ["sorry", "scratch"].iter().any(|word| said(&[word]))
        || [
            ["no", "wait"],
            ["i", "mean"],
            ["i", "meant"],
            ["make", "that"],
        ]
        .iter()
        .any(|taken| said(taken))
}
