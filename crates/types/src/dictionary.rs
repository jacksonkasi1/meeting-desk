//! The user's own words, as they want them written.

use crate::{AppError, ErrorCode, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;
use ts_rs::TS;

pub const MOST_WORDS: usize = 500;
/// Letters of each side of one entry.
pub const LONGEST_WORD: usize = 80;

#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct DictionaryWord {
    /// What the app wrote instead. Empty for a name that only has to be
    /// spelled as below.
    pub heard: String,
    pub write: String,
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
        let word = DictionaryWord {
            heard: plain(&word.heard),
            write: plain(&word.write),
        };
        let has_letters = |s: &str| s.chars().any(char::is_alphanumeric);
        if !has_letters(&word.write) || !word.heard.is_empty() && !has_letters(&word.heard) {
            return refuse("A word in the dictionary needs letters or digits.");
        }
        let longest = word.heard.chars().count().max(word.write.chars().count());
        if longest > LONGEST_WORD {
            return refuse("A word in the dictionary is too long.");
        }
        let key = if word.heard.is_empty() {
            &word.write
        } else {
            &word.heard
        };
        if !known.insert(key.to_lowercase()) {
            return refuse("This word is already in the dictionary.");
        }
        out.push(word);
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
    fn debug_text_hides_the_words() {
        assert!(!format!("{:?}", word("marker", "marker")).contains("marker"));
    }
}
