//! What is worth telling a person of all that the checker finds. Pure.

use md_types::{IssueKind, TextIssue};
use std::collections::HashSet;
use zeroize::Zeroize;

/// Mistakes shown in one text at most.
pub const MOST: usize = 20;
/// Above this share of its words, the text is probably in a language the
/// checker does not know, and marking all of it would only be noise.
const TOO_MANY: f64 = 0.4;
const FEW_WORDS: usize = 5;

/// A mistake and the word it is in. Places count UTF-16 units.
#[derive(Clone, PartialEq, Eq)]
pub struct Found {
    pub kind: IssueKind,
    pub from: usize,
    pub length: usize,
    pub word: String,
    pub suggestions: Vec<String>,
    pub note: Option<String>,
}

impl Drop for Found {
    fn drop(&mut self) {
        self.word.zeroize();
        self.suggestions.iter_mut().for_each(Zeroize::zeroize);
    }
}

/// Never shows the word.
impl std::fmt::Debug for Found {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Found({:?}, {}+{})", self.kind, self.from, self.length)
    }
}

impl Found {
    pub fn issue(&self) -> TextIssue {
        TextIssue {
            kind: self.kind,
            from: u32::try_from(self.from).unwrap_or(u32::MAX),
            length: u32::try_from(self.length).unwrap_or(0),
            suggestions: self.suggestions.clone(),
            note: self.note.clone(),
        }
    }

    pub fn end(&self) -> usize {
        self.from + self.length
    }
}

/// Words a person does not want marked: their own, and those they dismissed.
#[derive(Default)]
pub struct Known(HashSet<String>);

impl Known {
    pub fn new<'a>(words: impl IntoIterator<Item = &'a str>) -> Self {
        let mut known = Self::default();
        words.into_iter().for_each(|word| known.add(word));
        known
    }

    /// A name of several words is known by each of them.
    pub fn add(&mut self, words: &str) {
        let parts = words.split_whitespace().map(str::to_lowercase);
        self.0.extend(parts.filter(|w| !w.is_empty()));
    }

    fn has(&self, word: &str) -> bool {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        self.0.contains(&word.to_lowercase())
    }
}

/// No word of a language: a number, an address, a tag, an abbreviation, a
/// name in code.
fn is_no_word(word: &str, before: Option<char>) -> bool {
    let letters = word.chars().filter(|c| c.is_alphabetic()).count();
    let capitals = word.chars().filter(|c| c.is_uppercase()).count();
    letters < 2
        || word.chars().any(|c| c.is_numeric() || "_/\\@#:=<>{}[]|~^".contains(c))
        || matches!(before, Some('@' | '#' | '/' | '\\' | '.' | '_' | ':' | '$' | '-'))
        || (capitals > 1 && capitals == letters)
        // camelCase and the like.
        || word.chars().skip(1).any(char::is_uppercase)
}

/// What to show of `found` in `text`, at most [`MOST`]. Nothing when most of
/// the text is marked.
pub fn worth_showing(text: &str, found: Vec<Found>, known: &Known) -> Vec<Found> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let before = |from: usize| {
        let unit = from.checked_sub(1).and_then(|at| units.get(at));
        unit.and_then(|u| char::from_u32(u32::from(*u)))
    };
    let mut last_end = 0;
    let mut kept: Vec<Found> = vec![];
    for one in found {
        let spelling = one.kind == IssueKind::Spelling;
        let skip = one.length == 0
            || one.end() > units.len()
            // One mark for a place is enough.
            || (!kept.is_empty() && one.from < last_end)
            || known.has(&one.word)
            || (spelling && is_no_word(&one.word, before(one.from)));
        if !skip {
            last_end = one.end();
            kept.push(one);
        }
    }
    let words = text.split_whitespace().count();
    let misspelled = kept
        .iter()
        .filter(|f| f.kind == IssueKind::Spelling)
        .count();
    if words >= FEW_WORDS && misspelled as f64 > words as f64 * TOO_MANY {
        return vec![];
    }
    kept.truncate(MOST);
    kept
}

/// `text` with one mistake corrected. None when the place is not in it.
pub fn corrected(text: &str, found: &Found, replacement: &str) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let before = units.get(..found.from)?;
    let after = units.get(found.end()..)?;
    let mut new = String::from_utf16(before).ok()?;
    new.push_str(replacement);
    new.push_str(&String::from_utf16(after).ok()?);
    Some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spelling(text: &str, word: &str) -> Found {
        let from = text.find(word).unwrap();
        Found {
            kind: IssueKind::Spelling,
            from: text[..from].encode_utf16().count(),
            length: word.encode_utf16().count(),
            word: word.into(),
            suggestions: vec![],
            note: None,
        }
    }

    fn shown(text: &str, words: &[&str], known: &Known) -> Vec<String> {
        let found = words.iter().map(|w| spelling(text, w)).collect();
        let kept = worth_showing(text, found, known);
        kept.iter().map(|f| f.word.clone()).collect()
    }

    #[test]
    fn names_of_things_are_not_spelling_mistakes() {
        let text = "Ask @karthik about getUserName, the API_KEY, HTTPS and v2beta in #genral, then replly.";
        let marked = [
            "karthik",
            "getUserName",
            "API_KEY",
            "HTTPS",
            "v2beta",
            "genral",
            "replly",
        ];
        assert_eq!(shown(text, &marked, &Known::default()), ["replly"]);
    }

    #[test]
    fn a_persons_own_words_are_left_alone() {
        let text = "Karthik and Priya Raman will recieve the Kotak file on Monday morning.";
        let known = Known::new(["karthik", "Priya Raman"]);
        let marked = ["Karthik", "Raman", "recieve", "Kotak"];
        assert_eq!(shown(text, &marked, &known), ["recieve", "Kotak"]);
        let mut known = known;
        known.add("Kotak");
        assert_eq!(shown(text, &marked, &known), ["recieve"]);
    }

    #[test]
    fn a_text_in_an_unknown_language_is_not_marked_all_over() {
        let text = "naan nalaiku varuven, neenga eppo varinga sollunga";
        let marked = ["naan", "nalaiku", "varuven", "neenga", "eppo"];
        assert!(shown(text, &marked, &Known::default()).is_empty());
        // A short text with one mistake is still marked.
        assert_eq!(
            shown("Thnks a lot", &["Thnks"], &Known::default()),
            ["Thnks"]
        );
    }

    #[test]
    fn there_is_a_bound_and_no_two_marks_in_one_place() {
        let text = "aa ".repeat(200);
        let found: Vec<Found> = (0..60)
            .map(|n| Found {
                kind: IssueKind::Grammar,
                from: n * 3,
                length: 2,
                word: "aa".into(),
                suggestions: vec![],
                note: None,
            })
            .collect();
        assert_eq!(worth_showing(&text, found, &Known::default()).len(), MOST);
        let text = "He go to school every day with his friends.";
        let mut inside = spelling(text, "go");
        inside.kind = IssueKind::Grammar;
        let mut around = spelling(text, "He go");
        around.kind = IssueKind::Grammar;
        let kept = worth_showing(text, vec![around, inside], &Known::default());
        assert_eq!(kept.len(), 1);
        // Outside the text: never trusted.
        let mut beyond = spelling(text, "friends.");
        beyond.length = 50;
        assert!(worth_showing(text, vec![beyond], &Known::default()).is_empty());
    }

    #[test]
    fn one_mistake_is_corrected_where_it_stands() {
        let text = "Great 🎉 news, plese come.";
        let found = spelling(text, "plese");
        assert_eq!(found.from, 15);
        let new = corrected(text, &found, "please").unwrap();
        assert_eq!(new, "Great 🎉 news, please come.");
        let mut beyond = found.clone();
        beyond.from = 400;
        assert_eq!(corrected(text, &beyond, "x"), None);
    }

    #[test]
    fn the_word_is_never_printed() {
        let found = spelling("a secret word", "secret");
        assert!(!format!("{found:?}").contains("secret"));
    }
}
