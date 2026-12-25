//! The user's own words, as they want them written.

use crate::{AppError, ErrorCode, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;
use ts_rs::TS;

pub const MOST_WORDS: usize = 500;
/// Letters of each side of one entry.
pub const LONGEST_WORD: usize = 80;
/// Ways one name was heard.
pub const MOST_EXAMPLES: usize = 30;

#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DictionaryWord {
    /// What the app wrote instead. Empty for a name that only has to be
    /// spelled as below. Several are separated by commas.
    pub heard: String,
    pub write: String,
}

impl DictionaryWord {
    /// Every way it was heard, each on its own.
    pub fn examples(&self) -> impl Iterator<Item = &str> {
        self.heard
            .split([',', ';', '\n'])
            // "Robert Golsey." is also heard in the middle of a sentence.
            .map(|e| e.trim_matches(|c: char| c.is_whitespace() || ".!?\"“”".contains(c)))
            .filter(|e| !e.is_empty())
    }
}

/// Names of people and projects are nobody's business in a log.
impl fmt::Debug for DictionaryWord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DictionaryWord({} bytes)", self.write.len())
    }
}

/// Without spaces around them, or why they cannot be saved.
pub fn checked_dictionary(words: Vec<DictionaryWord>) -> Result<Vec<DictionaryWord>> {
    let refuse = |why: &str| Err(AppError::new(ErrorCode::InvalidInput, why));
    if words.len() > MOST_WORDS {
        return refuse("The dictionary is full. Remove a word first.");
    }
    let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut known = HashSet::new();
    let mut out = Vec::with_capacity(words.len());
    for word in words {
        let mut examples: Vec<String> = vec![];
        for example in word.examples().map(plain) {
            let is_same = |e: &String| e.to_lowercase() == example.to_lowercase();
            if !examples.iter().any(is_same) {
                examples.push(example);
            }
        }
        if examples.is_empty() && !word.heard.trim().is_empty() {
            return refuse("A word in the dictionary needs letters or digits.");
        }
        let has_letters = |s: &str| s.chars().any(char::is_alphanumeric);
        let write = plain(&word.write);
        if !has_letters(&write) || !examples.iter().all(|e| has_letters(e)) {
            return refuse("A word in the dictionary needs letters or digits.");
        }
        let is_long = |w: &String| w.chars().count() > LONGEST_WORD;
        if is_long(&write) || examples.iter().any(is_long) {
            return refuse("A word in the dictionary is too long.");
        }
        if examples.len() > MOST_EXAMPLES {
            return refuse("This word has too many examples. Remove some first.");
        }
        // A name without examples stands for itself.
        let keys: Vec<String> = match examples.is_empty() {
            true => vec![write.to_lowercase()],
            false => examples.iter().map(|e| e.to_lowercase()).collect(),
        };
        if !keys.into_iter().all(|key| known.insert(key)) {
            return refuse("This word is already in the dictionary.");
        }
        out.push(DictionaryWord {
            heard: examples.join(", "),
            write,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(heard: &str, write: &str) -> DictionaryWord {
        DictionaryWord {
            heard: heard.into(),
            write: write.into(),
        }
    }

    #[test]
    fn words_are_checked_before_they_are_saved() {
        let ok = |words: &[DictionaryWord]| checked_dictionary(words.to_vec());
        let saved = ok(&[word("  exa   project ", " Exa Project"), word("", "ஆஷா")]);
        assert_eq!(
            saved.unwrap(),
            [word("exa project", "Exa Project"), word("", "ஆஷா")]
        );
        assert!(ok(&[word("a", "")]).is_err());
        assert!(ok(&[word("...", "Exa")]).is_err());
        assert!(ok(&[word("exa", "Exa"), word("Exa", "EXA")]).is_err());
        assert!(ok(&[word("", &"a".repeat(LONGEST_WORD + 1))]).is_err());
        let many: Vec<_> = (0..=MOST_WORDS)
            .map(|n| word("", &format!("n{n}")))
            .collect();
        assert!(ok(&many).is_err());
        assert!(ok(&many[1..]).is_ok());
    }

    #[test]
    fn every_example_counts_on_its_own() {
        let one = word(
            "RKS meaner,AK Mina Rom, ak mina rom;  RG  Mina Rom.,",
            "RK Meenaram",
        );
        let saved = checked_dictionary(vec![one]).unwrap();
        assert_eq!(saved[0].heard, "RKS meaner, AK Mina Rom, RG Mina Rom");
        assert_eq!(saved[0].examples().count(), 3);
        // Saved by an earlier version.
        let old: Vec<_> = word("Robert Golsey.", "")
            .examples()
            .map(str::to_owned)
            .collect();
        assert_eq!(old, ["Robert Golsey"]);
        let twice = vec![word("a1, b1", "A"), word("c1, B1", "C")];
        assert!(checked_dictionary(twice).is_err());
        assert!(checked_dictionary(vec![word("a1, ...", "A")]).is_ok());
        assert!(checked_dictionary(vec![word(" , ", "A")]).is_err());
        let many: Vec<_> = (0..=MOST_EXAMPLES).map(|n| format!("e{n}")).collect();
        assert!(checked_dictionary(vec![word(&many.join(","), "A")]).is_err());
    }

    #[test]
    fn debug_text_hides_the_words() {
        assert!(!format!("{:?}", word("marker", "marker")).contains("marker"));
    }
}
