//! "Change Karoor to Karur": one word for another, exactly as asked. Needs no
//! model, and is therefore always right.

use super::request::Request;

const MOST_WORDS: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct Swap {
    pub from: String,
    pub to: String,
}

/// None unless what is to be replaced really occurs in `text`.
pub fn wanted(request: &Request, text: &str) -> Option<Swap> {
    if !request.has(&[
        "change",
        "correct",
        "replace",
        "rename",
        "fix",
        "should be",
        "not",
        "instead",
        "spell*",
    ]) {
        return None;
    }
    let asked = &request.text;
    let clean = |s: &str| {
        let marks = |c: char| {
            c.is_whitespace()
                || matches!(
                    c,
                    '"' | '“' | '”' | '\'' | '‘' | '’' | '.' | ',' | ':' | '`'
                )
        };
        s.trim_matches(marks).to_owned()
    };
    let mut found = None;
    for (mark, turned) in [
        (" should be ", false),
        (" to ", false),
        (" with ", false),
        (", not ", true),
        (" instead of ", true),
    ] {
        let Some(at) = find(asked, mark) else {
            continue;
        };
        let (left, right) = (&asked[..at], &asked[at + mark.len()..]);
        let (old, new) = if turned { (right, left) } else { (left, right) };
        // The old words are next to the mark and must be in the text.
        let old: Vec<&str> = old.split_whitespace().collect();
        let near = |n: usize| {
            let part = if turned {
                &old[..n]
            } else {
                &old[old.len() - n..]
            };
            clean(&part.join(" "))
        };
        let from = (1..=old.len().min(MOST_WORDS))
            .rev()
            .map(near)
            .find(|part| part.chars().count() > 1 && occurs(text, part));
        let new: Vec<&str> = new.split_whitespace().collect();
        let to = if turned {
            last_words(&new)
        } else {
            first_words(&new)
        };
        let to = clean(&to);
        if let (Some(from), false) = (from, to.is_empty()) {
            if from != to && (is_name(&from) || alike(&from, &to)) {
                found = Some(Swap { from, to });
                break;
            }
        }
    }
    found
}

/// "It is spelled wrong, it is Karur": the name a person gives, for the word
/// in the passage that looks like it.
pub fn misheard(request: &Request, text: &str) -> Option<Swap> {
    let trim = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
    let said: Vec<String> = text.split_whitespace().map(trim).collect();
    let mut found: Vec<Swap> = vec![];
    // The first word begins with a capital letter anyway.
    for name in request.text.split_whitespace().skip(1).map(trim) {
        let is_name = name.chars().next().is_some_and(char::is_uppercase);
        if !is_name || name.chars().count() < 4 || occurs(text, &name) {
            continue;
        }
        let like = said.iter().find(|w| {
            let longest = w.chars().count().max(name.chars().count());
            distance(&w.to_lowercase(), &name.to_lowercase()) * 3 <= longest
        });
        if let Some(like) = like {
            found.push(Swap {
                from: like.clone(),
                to: name,
            });
        }
    }
    (found.len() == 1).then(|| found.remove(0))
}

/// "Change the rent to 50,000" wants another sentence, not other letters.
fn is_name(words: &str) -> bool {
    words
        .chars()
        .any(|c| c.is_uppercase() || c.is_ascii_digit())
}

/// One is a slip of the pen for the other.
fn alike(a: &str, b: &str) -> bool {
    distance(a, b) * 2 <= a.chars().count().max(b.chars().count())
}

/// Letters to change, add or leave out to get from one to the other.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut before = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let other = before + usize::from(x != y);
            before = row[j + 1];
            row[j + 1] = other.min(before + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// Without a change of case the position could be wrong.
fn find(text: &str, mark: &str) -> Option<usize> {
    text.find(mark)
}

/// Up to the place it is meant for: "to Karur in the summary".
fn first_words(words: &[&str]) -> String {
    const ENDS: &[&str] = &[
        "in",
        "everywhere",
        "throughout",
        "on",
        "at",
        "please",
        "wherever",
        "for",
        "and",
    ];
    let mut out = vec![];
    for word in words.iter().take(MOST_WORDS) {
        if ENDS.contains(&word.to_lowercase().as_str()) {
            break;
        }
        out.push(*word);
        if word.ends_with(['.', ',', ';', '"', '”']) {
            break;
        }
    }
    out.join(" ")
}

/// "They said Karur, not Karoor": the last word before the mark, or what
/// stands in quotation marks.
fn last_words(words: &[&str]) -> String {
    words.last().map(|w| (*w).to_owned()).unwrap_or_default()
}

fn boundary(text: &str, at: usize, length: usize) -> bool {
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    !letter(text[..at].chars().next_back()) && !letter(text[at + length..].chars().next())
}

/// Places of `word` as a whole word, whatever its case.
fn places(text: &str, word: &str) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut at = 0;
    while at < text.len() {
        match starts(&text[at..], word) {
            Some(length) if boundary(text, at, length) => {
                out.push((at, length));
                at += length;
            }
            _ => at += text[at..].chars().next().map_or(1, char::len_utf8),
        }
    }
    out
}

/// The length of `word` at the beginning of `text`, compared letter by letter.
fn starts(text: &str, word: &str) -> Option<usize> {
    let mut length = 0;
    let mut letters = text.chars();
    for wanted in word.chars() {
        let c = letters.next()?;
        if !c.to_lowercase().eq(wanted.to_lowercase()) {
            return None;
        }
        length += c.len_utf8();
    }
    Some(length)
}

pub fn occurs(text: &str, word: &str) -> bool {
    !word.is_empty() && !places(text, word).is_empty()
}

impl Swap {
    pub fn apply(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        for (at, length) in places(text, &self.from) {
            out.push_str(&text[last..at]);
            out.push_str(&self.to);
            last = at + length;
        }
        out.push_str(&text[last..]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn swap(request: &str, text: &str) -> Option<(String, String)> {
        wanted(&Request::new(request), text).map(|s| (s.from, s.to))
    }

    #[test]
    fn the_words_are_taken_from_the_request() {
        let text = "We called karoor bank about Kavita Rao.";
        let pair = |a: &str, b: &str| Some((a.to_owned(), b.to_owned()));
        assert_eq!(
            swap("Change Karoor to Karur in the transcript", text),
            pair("Karoor", "Karur")
        );
        assert_eq!(
            swap("They said Karur, not Karoor", text),
            pair("Karoor", "Karur")
        );
        assert_eq!(
            swap(
                "Replace \"Kavita Rao\" with \"Kavitha Rao\" everywhere",
                text
            ),
            pair("Kavita Rao", "Kavitha Rao")
        );
        assert_eq!(
            swap("Karoor should be Karur.", text),
            pair("Karoor", "Karur")
        );
        assert_eq!(swap("Change Canon to Nikon", text), None);
        assert_eq!(
            swap("change kavita to kavitha", "kavita"),
            pair("kavita", "kavitha")
        );
        assert_eq!(swap("Change about to something about cars", text), None);
        assert_eq!(swap("Translate this to Tamil", text), None);
    }

    #[test]
    fn a_misheard_name_is_found_by_its_likeness() {
        let find = |r: &str, t: &str| misheard(&Request::new(r), t).map(|s| (s.from, s.to));
        let text = "The karoor team said it needs two weeks, Kavita.";
        let pair = Some(("karoor".to_owned(), "Karur".to_owned()));
        let request = "The bank is spelled wrong, it is Karur. Correct it";
        assert_eq!(find(request, text), pair);
        assert_eq!(find("Kindly fix the grammar", text), None);
        assert_eq!(find("It is Mumbai", text), None);
    }

    #[test]
    fn only_whole_words_are_replaced() {
        let swap = Swap {
            from: "Ann".into(),
            to: "Asha".into(),
        };
        assert_eq!(
            swap.apply("Ann, ann and Annual; İAnn"),
            "Asha, Asha and Annual; İAnn"
        );
        assert!(!occurs("Annual", "Ann") && occurs("ரவி வந்தார்", "ரவி"));
    }
}
