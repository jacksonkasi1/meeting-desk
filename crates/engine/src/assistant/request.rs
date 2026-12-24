//! What a person typed, and quick questions about its words.

use super::language;
use crate::text::plain;

#[derive(Debug, Clone)]
pub struct Request {
    /// As typed, without marks a model is steered with.
    pub text: String,
    /// Lower case words with single spaces around each.
    padded: String,
}

const POLITE: &[&str] = &[
    "please",
    "kindly",
    "can",
    "could",
    "would",
    "will",
    "you",
    "hey",
    "hi",
    "hello",
    "ok",
    "okay",
    "now",
    "just",
    "then",
    "assistant",
    "i",
    "want",
    "to",
    "need",
    "like",
    "d",
    "let",
    "s",
    "and",
    "also",
    "दया",
    "कृपया",
    "தயவுசெய்து",
];

impl Request {
    pub fn new(text: &str) -> Self {
        let text = plain(text);
        let mut padded = String::from(" ");
        for word in words(&text) {
            padded.push_str(&word);
            padded.push(' ');
        }
        Self { text, padded }
    }

    /// Whether any of these occurs: as a whole word in Latin letters, or as
    /// its beginning when it ends with `*`; anywhere in other scripts, whose
    /// words take endings.
    pub fn has(&self, any: &[&str]) -> bool {
        any.iter().any(|w| self.position(w).is_some())
    }

    fn position(&self, word: &str) -> Option<usize> {
        if !word.is_ascii() {
            return self.padded.find(word);
        }
        match word.strip_suffix('*') {
            Some(start) => self.padded.find(&format!(" {start}")),
            None => self.padded.find(&format!(" {word} ")),
        }
    }

    pub fn words(&self) -> impl Iterator<Item = &str> + Clone {
        self.padded.split_whitespace()
    }

    /// The first word that says something: "Could you please open" is "open".
    pub fn first(&self) -> &str {
        let mut words = self.words();
        let found = words.find(|w| !POLITE.contains(w));
        found.unwrap_or_default()
    }

    pub fn starts_with(&self, any: &[&str]) -> bool {
        let first = self.first();
        any.iter().any(|w| match w.strip_suffix('*') {
            Some(start) => first.starts_with(start),
            None if w.is_ascii() => first == *w,
            None => first.starts_with(w),
        })
    }

    pub fn is_question(&self) -> bool {
        self.text.trim_end().ends_with(['?', '？'])
    }

    /// The language to answer in: the one asked for, or that of the request.
    pub fn language(&self) -> &'static str {
        language::written(&self.text).unwrap_or("English")
    }

    pub fn wanted_language(&self) -> Option<&'static str> {
        language::named(&self.text)
    }

    /// What stands between quotation marks.
    pub fn quoted(&self) -> Option<&str> {
        const PAIRS: [(char, char); 5] =
            [('"', '"'), ('“', '”'), ('‘', '’'), ('\'', '\''), ('`', '`')];
        PAIRS.iter().find_map(|(open, close)| {
            let from = self.text.find(*open)?;
            // The apostrophe in "Ravi's" opens nothing.
            let before = self.text[..from].chars().next_back();
            if before.is_some_and(char::is_alphanumeric) {
                return None;
            }
            let rest = &self.text[from + open.len_utf8()..];
            let inside = rest[..rest.find(*close)?].trim();
            (!inside.is_empty()).then_some(inside)
        })
    }

    /// Whether a name was really given, even with an ending: "ரவியை" gives
    /// "ரவி".
    pub fn gives(&self, name: &str) -> bool {
        appears(name, &self.padded)
    }
}

/// Letters, digits and the signs that belong to them in Indian scripts.
pub fn words(text: &str) -> Vec<String> {
    let part = |c: char| c.is_alphanumeric() || is_sign(c);
    text.to_lowercase()
        .split(|c| !part(c))
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

/// Vowel signs and the like are no letters for Rust.
fn is_sign(c: char) -> bool {
    matches!(u32::from(c), 0x0300..=0x036F | 0x0900..=0x0DFF | 0x200C..=0x200D)
}

/// Whether every word of `name` is in `text`, which may add endings.
pub fn appears(name: &str, text: &str) -> bool {
    let name = words(name);
    let text = words(text);
    !name.is_empty()
        && name.iter().all(|wanted| {
            text.iter()
                .any(|w| w == wanted || !wanted.is_ascii() && w.starts_with(stem(wanted)))
        })
}

/// Endings change the last sign: "ரவி", "ரவியை"; "குமார்", "குமாரை".
fn stem(word: &str) -> &str {
    let last = word.char_indices().next_back();
    match last {
        Some((at, c)) if at > 0 && is_sign(c) && word.chars().count() > 2 => &word[..at],
        _ => word,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_found_with_the_care_each_script_needs() {
        let r = Request::new("Could you please open the budget-meeting?");
        assert_eq!(r.first(), "open");
        assert!(r.is_question() && r.starts_with(&["open"]));
        assert!(r.has(&["meet*"]) && !r.has(&["meet"]) && r.has(&["budget meeting"]));
        let r = Request::new("சுருக்கத்தை திருத்து");
        assert!(r.has(&["சுருக்க"]) && r.has(&["திருத்த", "திருத்து"]));
        assert_eq!(r.language(), "Tamil");
    }

    #[test]
    fn quotes_and_names() {
        let r = Request::new("Rename Ravi's meeting to \"Rent, May\"");
        assert_eq!(r.quoted(), Some("Rent, May"));
        assert_eq!(Request::new("It's Ravi's").quoted(), None);
        assert!(r.gives("ravi") && !r.gives("Asha"));
        let r = Request::new("பேச்சாளர் 1 ஐ குமாராக மாற்று, ரவியை அல்ல");
        assert!(r.gives("ரவி") && r.gives("குமார்") && !r.gives("ஆஷா"));
    }
}
