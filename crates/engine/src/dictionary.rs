//! Writes the user's own words as they want them. Whole words only, once over
//! the text: what was put in is never replaced again.

mod similar;

use crate::learn::{is_known, sound};
use md_types::DictionaryWord;
use std::collections::HashMap;

/// Bytes of names a speech model is told in advance. More would leave some
/// models too little room for what is said.
const HINT_BYTES: usize = 240;
/// Letters of a name that is also found by its sound.
const SHORTEST_BY_SOUND: usize = 4;

pub struct Dictionary {
    entries: Vec<Entry>,
    /// Entries by their first letter, longest first.
    first: HashMap<char, Vec<usize>>,
    names: Vec<String>,
}

struct Entry {
    /// In small letters, one space between words.
    from: Vec<char>,
    to: String,
    /// Already right, so only its capitals may change.
    same: bool,
    /// Was heard with a capital: a name that may also be an ordinary word.
    capital: bool,
    /// Stands here only so that nothing inside it is replaced.
    protects: bool,
}

impl Dictionary {
    pub fn new(words: &[DictionaryWord]) -> Self {
        let mut entries: Vec<Entry> = vec![];
        for word in words.iter().filter(|w| !w.write.trim().is_empty()) {
            let is_name = word.examples().next().is_none();
            for heard in word.examples() {
                entries.push(Entry {
                    from: folded(heard),
                    to: word.write.clone(),
                    same: false,
                    capital: heard.starts_with(char::is_uppercase),
                    protects: false,
                });
            }
            entries.push(Entry {
                from: folded(&word.write),
                to: word.write.clone(),
                same: true,
                capital: false,
                protects: !is_name,
            });
        }
        entries.retain(|e| !e.from.is_empty());
        let mut first: HashMap<char, Vec<usize>> = HashMap::new();
        for (n, entry) in entries.iter().enumerate() {
            first.entry(entry.from[0]).or_default().push(n);
        }
        for of_letter in first.values_mut() {
            // What a person asked to replace goes before what is only guarded.
            of_letter.sort_by_key(|n| {
                let e = &entries[*n];
                (std::cmp::Reverse(e.from.len()), e.protects, *n)
            });
        }
        let names = words.iter().map(|w| w.write.clone()).collect();
        Self {
            entries,
            first,
            names,
        }
    }

    pub fn apply(&self, text: &str) -> String {
        if self.entries.is_empty() {
            return text.to_owned();
        }
        let letters: Vec<(usize, char)> = text.char_indices().collect();
        let place = |at: usize| letters.get(at).map_or(text.len(), |l| l.0);
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        while at < letters.len() {
            match self.found(&letters, at) {
                Some((entry, to)) => {
                    out.push_str(&entry.written(&text[place(at)..place(to)]));
                    at = to;
                }
                None => {
                    out.push(letters[at].1);
                    at += 1;
                }
            }
        }
        out
    }

    /// The longest entry that begins here, and where it ends.
    fn found(&self, letters: &[(usize, char)], at: usize) -> Option<(&Entry, usize)> {
        if !is_edge(letters, at) {
            return None;
        }
        let of_letter = self.first.get(&fold(letters[at].1))?;
        of_letter.iter().find_map(|n| {
            let entry = &self.entries[*n];
            let to = entry.ends(letters, at)?;
            // "Rose" for "Roz" leaves the flower alone.
            let is_word = || is_known(&entry.from.iter().collect::<String>());
            if entry.capital && letters[at].1.is_lowercase() && is_word() {
                return None;
            }
            is_edge(letters, to).then_some((entry, to))
        })
    }

    /// The same for words just dictated, where a name also counts in another
    /// spelling that sounds like it: "Karthick" for "Karthik".
    /// With `similar`, phrases that only come close to one also count.
    pub fn apply_to_speech(&self, text: &str, similar: bool) -> String {
        let text = self.with_names(&self.apply(text), &is_known);
        if similar {
            self.with_similar(&text, &is_known)
        } else {
            text
        }
    }

    /// In doubt a word stays: if two names sound like that, or if it is a word
    /// of its own.
    fn with_names(&self, text: &str, is_known: &dyn Fn(&str) -> bool) -> String {
        let names: Vec<(String, &str)> = self
            .names
            .iter()
            .filter(|n| is_name(n))
            .map(|n| (sound(n), &**n))
            .collect();
        if names.is_empty() {
            return text.to_owned();
        }
        let is_letter = |c: char| c.is_alphabetic() || is_sign(c);
        let mut out = String::with_capacity(text.len());
        for piece in text.split_inclusive(|c| !is_letter(c)) {
            let word = piece.trim_end_matches(|c| !is_letter(c));
            let by_sound = || {
                let heard = sound(word);
                let mut fitting = names.iter().filter(|(s, _)| *s == heard);
                let name = fitting.next()?.1;
                let is_one = fitting.all(|(_, other)| *other == name);
                let is_mine = self.names.iter().any(|n| n.eq_ignore_ascii_case(word));
                (is_one && !is_mine && !is_known(word)).then_some(name)
            };
            let fits = word.len() >= SHORTEST_BY_SOUND && word.is_ascii();
            match fits.then(by_sound).flatten() {
                Some(name) => {
                    out.push_str(name);
                    out.push_str(&piece[word.len()..]);
                }
                None => out.push_str(piece),
            }
        }
        out
    }

    /// Whether a rewritten text still has every word of this dictionary that
    /// was there before.
    pub fn is_kept(&self, before: &str, after: &str) -> bool {
        self.names
            .iter()
            .all(|n| !before.contains(&**n) || after.contains(&**n))
    }

    /// Names for a speech model to expect, the latest first.
    pub fn hints(&self) -> Vec<String> {
        let mut left = HINT_BYTES;
        let mut out: Vec<String> = vec![];
        for name in self.names.iter().rev() {
            // Two for the comma between them.
            let size = name.len() + 2;
            if size <= left && !out.contains(name) {
                left -= size;
                out.push(name.clone());
            }
        }
        out
    }
}

impl Entry {
    fn ends(&self, letters: &[(usize, char)], from: usize) -> Option<usize> {
        let mut at = from;
        for wanted in &self.from {
            let (_, c) = letters.get(at)?;
            if *wanted == ' ' {
                // "Exa-Project" is also two words, those on two lines are not.
                let gap = letters[at..].iter().take_while(|(_, c)| is_gap(*c)).count();
                if gap == 0 {
                    return None;
                }
                at += gap;
            } else if fold(*c) == *wanted {
                at += 1;
            } else {
                return None;
            }
        }
        Some(at)
    }

    fn written(&self, found: &str) -> String {
        let has_capitals = self.to.chars().any(char::is_uppercase);
        if self.protects || self.same && !has_capitals {
            return found.to_owned();
        }
        let begins_large = found.chars().next().is_some_and(char::is_uppercase);
        let mut letters = self.to.chars();
        match letters.next() {
            // The beginning of a sentence, unless capitals were chosen.
            Some(first) if begins_large && !has_capitals => {
                first.to_uppercase().chain(letters).collect()
            }
            _ => self.to.clone(),
        }
    }
}

fn is_name(word: &str) -> bool {
    word.len() >= SHORTEST_BY_SOUND
        && word.starts_with(|c: char| c.is_ascii_uppercase())
        && word.chars().all(|c| c.is_ascii_alphabetic())
}

fn is_gap(c: char) -> bool {
    c == '-' || c.is_whitespace() && c != '\n'
}

fn fold(c: char) -> char {
    match c {
        '’' => '\'',
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

fn folded(text: &str) -> Vec<char> {
    let mut out: Vec<char> = vec![];
    for c in text.trim().chars() {
        if !is_gap(c) {
            out.push(fold(c));
        } else if out.last().is_some_and(|l| *l != ' ') {
            out.push(' ');
        }
    }
    out
}

/// Whether a word can begin or end here.
fn is_edge(letters: &[(usize, char)], at: usize) -> bool {
    let (Some(before), Some(after)) = (at.checked_sub(1), letters.get(at)) else {
        return true;
    };
    let before = letters[before].1;
    let joined = is_in_word(before) && is_in_word(after.1);
    !joined || has_no_spaces(before) && has_no_spaces(after.1) && !is_sign(after.1)
}

fn is_in_word(c: char) -> bool {
    c.is_alphanumeric() || is_sign(c)
}

/// Signs that belong to the letter before them but are no letters to Rust,
/// and the joiners between them.
pub(crate) fn is_sign(c: char) -> bool {
    matches!(
        c as u32,
        0x0300..=0x036F
            | 0x0610..=0x061A
            | 0x064B..=0x065F
            | 0x0900..=0x0903
            | 0x093A..=0x094F
            | 0x0E31
            | 0x0E34..=0x0E3A
            | 0x0E47..=0x0E4E
            | 0x200C
            | 0x200D
    ) || ('\u{980}'..='\u{D7F}').contains(&c) && !c.is_alphanumeric()
}

/// Chinese, Japanese and Thai: nothing shows where a word ends.
fn has_no_spaces(c: char) -> bool {
    matches!(c as u32, 0x0E00..=0x0E7F | 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dictionary(words: &[(&str, &str)]) -> Dictionary {
        let words: Vec<_> = words
            .iter()
            .map(|(heard, write)| DictionaryWord {
                heard: (*heard).into(),
                write: (*write).into(),
            })
            .collect();
        Dictionary::new(&words)
    }

    fn all(words: &[(&str, &str)], cases: &[(&str, &str)]) {
        let dictionary = dictionary(words);
        for (said, written) in cases {
            assert_eq!(dictionary.apply(said), *written, "said: {said}");
        }
    }

    #[test]
    fn each_of_several_examples_is_replaced() {
        all(
            &[
                (
                    "RKS meaner,AK Mina Rom, AK is me around, RG Mina Rom",
                    "RK Meenaram",
                ),
                ("Robert Golsey.", "Robert Kolsi"),
            ],
            &[
                ("RKS meaner.", "RK Meenaram."),
                ("Ask AK Mina Rom about it", "Ask RK Meenaram about it"),
                ("ak is me around, please", "RK Meenaram, please"),
                (
                    "RG Mina Rom and Robert Golsey came",
                    "RK Meenaram and Robert Kolsi came",
                ),
                ("The meaner is around", "The meaner is around"),
            ],
        );
    }

    #[test]
    fn whole_words_and_phrases_are_replaced() {
        all(
            &[
                ("extra project", "Exa Project"),
                ("exa", "Exa"),
                ("cooper netties", "Kubernetes"),
            ],
            &[
                ("The extra project is late.", "The Exa Project is late."),
                ("Extra-Project, please.", "Exa Project, please."),
                ("exa's plan (exa)", "Exa's plan (Exa)"),
                ("We run Cooper  Netties.", "We run Kubernetes."),
                (
                    "An example, a hexagon, extra projects",
                    "An example, a hexagon, extra projects",
                ),
                ("1. extra\n2. project", "1. extra\n2. project"),
                ("", ""),
            ],
        );
    }

    #[test]
    fn capitals_are_kept_as_chosen_or_as_the_sentence_needs() {
        all(
            &[
                ("color", "colour"),
                ("", "iPhone"),
                ("", "Asha"),
                ("i phone", "iPhone"),
            ],
            &[
                ("Color it. The color.", "Colour it. The colour."),
                (
                    "Iphone and IPHONE and i phone",
                    "iPhone and iPhone and iPhone",
                ),
                ("asha and ASHA", "Asha and Asha"),
            ],
        );
        // A name in small letters changes nothing.
        all(&[("", "npm")], &[("NPM and Npm", "NPM and Npm")]);
    }

    #[test]
    fn what_is_right_already_stays() {
        all(
            &[
                ("desk", "Meeting Desk"),
                ("aple", "Apple"),
                ("a", "b"),
                ("b", "a"),
            ],
            &[
                (
                    "The desk is Meeting Desk.",
                    "The Meeting Desk is Meeting Desk.",
                ),
                ("An apple and an aple", "An apple and an Apple"),
                ("a b", "b a"),
            ],
        );
    }

    #[test]
    fn the_longest_one_wins() {
        all(
            &[("new york", "NY"), ("new", "old"), ("new york city", "NYC")],
            &[("new york city, new york, new", "NYC, NY, old")],
        );
    }

    #[test]
    fn it_works_in_any_script() {
        all(
            &[
                ("ஆசா", "ஆஷா"),
                ("कोमल", "Komal"),
                ("東京と", "東京都"),
                ("ravi", "ரவி"),
            ],
            &[
                ("ஆசா வந்தாள். ஆசாவை பார்", "ஆஷா வந்தாள். ஆசாவை பார்"),
                ("कोमल बैंक, कोमली", "Komal बैंक, कोमली"),
                ("私は東京とに住む", "私は東京都に住む"),
                ("Ravi வந்தான்", "ரவி வந்தான்"),
            ],
        );
        // A vowel sign after it makes it another word.
        all(&[("क", "ख")], &[("क की क्या क", "ख की क्या ख")]);
    }

    #[test]
    fn a_rewritten_text_has_to_keep_the_words() {
        let d = dictionary(&[("exa", "exa-core"), ("", "Asha")]);
        assert!(d.is_kept("Ask Asha about exa-core", "Please ask Asha about exa-core."));
        assert!(!d.is_kept("Ask Asha about exa-core", "Please ask Asha about Exa Core."));
        assert!(d.is_kept("Nothing here", "Nothing at all"));
    }

    #[test]
    fn hints_are_few_and_the_latest() {
        let words: Vec<(String, String)> = (0..100)
            .map(|n| (String::new(), format!("Name{n:02}")))
            .collect();
        let words: Vec<_> = words.iter().map(|(a, b)| (&**a, &**b)).collect();
        let hints = dictionary(&words).hints();
        assert_eq!(hints[0], "Name99");
        assert_eq!(hints.len(), HINT_BYTES / 8);
        assert!(dictionary(&[]).hints().is_empty());
    }

    #[test]
    fn a_full_dictionary_takes_no_time() {
        let words: Vec<_> = (0..500)
            .map(|n| (format!("word number {n}"), format!("Name {n}")))
            .collect();
        let words: Vec<_> = words.iter().map(|(a, b)| (&**a, &**b)).collect();
        let d = dictionary(&words);
        let text = "this is word number 499 and wording without end ".repeat(200);
        let began = std::time::Instant::now();
        assert!(d.apply(&text).contains("Name 499 and"));
        assert!(began.elapsed() < std::time::Duration::from_secs(1));
    }

    #[test]
    fn a_name_that_is_also_a_word_needs_its_capital() {
        let word = |heard: &str, write: &str| DictionaryWord {
            heard: heard.into(),
            write: write.into(),
        };
        let words = Dictionary::new(&[word("Rose", "Roz"), word("Kartik", "Karthik")]);
        assert_eq!(words.apply("Ask Rose for a rose."), "Ask Roz for a rose.");
        assert_eq!(words.apply("ask kartik"), "ask Karthik");
    }

    #[test]
    fn a_name_is_found_by_its_sound() {
        let d = dictionary(&[("Kartik", "Karthik"), ("", "Reid"), ("", "Exa Project")]);
        let known = |w: &str| matches!(w, "reid" | "read" | "reed" | "report");
        for (said, written) in [
            ("Ask Karthick, please.", "Ask Karthik, please."),
            ("Carthik's plan and carthic", "Karthik's plan and Karthik"),
            ("1. Karthick\n2. Milk", "1. Karthik\n2. Milk"),
        ] {
            assert_eq!(d.with_names(&d.apply(said), &known), written);
        }
        for said in [
            "Kavitha and Martin and Karan are here.",
            "Did you read the report about the cart and the attic?",
            "It is a big car trick, quick, with a kart.",
            "karthikeyan@example.com",
            "",
        ] {
            assert_eq!(d.with_names(said, &known), said);
        }
        // Two people whose names sound alike.
        let two = dictionary(&[("", "Karthik"), ("", "Kartik")]);
        for said in ["Karthick", "Kartik and Karthik"] {
            assert_eq!(two.with_names(said, &known), said);
        }
        // Found as a word people say.
        let d = dictionary(&[("", "Reede")]);
        assert_eq!(d.with_names("A reede", &|_| true), "A reede");
        // Only names.
        let d = dictionary(&[("", "kubectl"), ("", "Jon")]);
        assert_eq!(
            d.with_names("cubectl, John, Jonn", &known),
            "cubectl, John, Jonn"
        );
    }
}
