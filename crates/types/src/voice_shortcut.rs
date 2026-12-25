//! Longer texts a person has written with a few words of their own.

use crate::{AppError, DictionaryWord, ErrorCode, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;
use ts_rs::TS;

pub const MOST_SHORTCUTS: usize = 200;
/// Letters of what is said.
pub const SHORTEST_PHRASE: usize = 2;
pub const LONGEST_PHRASE: usize = 60;
/// Letters of what is written.
pub const LONGEST_TEXT: usize = 4000;

#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct VoiceShortcut {
    pub say: String,
    /// Written exactly like this, with its lines.
    pub write: String,
}

/// Addresses and signatures are nobody's business in a log.
impl fmt::Debug for VoiceShortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (say, write) = (self.say.len(), self.write.len());
        write!(f, "VoiceShortcut({say} bytes, {write} bytes)")
    }
}

/// The words of a phrase as they are compared: signs and capitals differ from
/// one time to the next.
pub fn phrase_words(phrase: &str) -> Vec<String> {
    phrase
        .split_whitespace()
        .map(|word| {
            let is_sign = |c: char| c.is_ascii_punctuation() || "“”‘’…।".contains(c);
            word.trim_matches(is_sign).to_lowercase().replace('’', "'")
        })
        .filter(|word| !word.is_empty())
        .collect()
}

/// As they are saved, or why they cannot be. `dictionary` has to be checked
/// before: a word it replaces would never be heard here.
pub fn checked_shortcuts(
    shortcuts: Vec<VoiceShortcut>,
    dictionary: &[DictionaryWord],
) -> Result<Vec<VoiceShortcut>> {
    let refuse = |why: &str| Err(AppError::new(ErrorCode::InvalidInput, why));
    if shortcuts.len() > MOST_SHORTCUTS {
        return refuse("There are too many voice shortcuts. Remove one first.");
    }
    let heard: HashSet<_> = dictionary
        .iter()
        .flat_map(|w| w.examples().map(phrase_words))
        .collect();
    let mut known = HashSet::new();
    let mut out = Vec::with_capacity(shortcuts.len());
    for shortcut in shortcuts {
        let say = shortcut
            .say
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let write = shortcut.write.replace("\r\n", "\n").trim().to_owned();
        let words = phrase_words(&say);
        let letters = say.chars().filter(|c| c.is_alphanumeric()).count();
        if letters < SHORTEST_PHRASE || say.chars().count() > LONGEST_PHRASE {
            return refuse("What you say needs 2 to 60 letters.");
        }
        if write.is_empty() {
            return refuse("A voice shortcut needs a text to write.");
        }
        if write.chars().count() > LONGEST_TEXT {
            return refuse("The text of a voice shortcut can have at most 4000 letters.");
        }
        if heard.contains(&words) {
            return refuse("These words are already in the dictionary.");
        }
        if !known.insert(words) {
            return refuse("You already say these words for another voice shortcut.");
        }
        out.push(VoiceShortcut { say, write });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(say: &str, write: &str) -> VoiceShortcut {
        VoiceShortcut {
            say: say.into(),
            write: write.into(),
        }
    }

    #[test]
    fn shortcuts_are_checked_before_they_are_saved() {
        let ok = |all: &[VoiceShortcut]| checked_shortcuts(all.to_vec(), &[]);
        assert_eq!(
            ok(&[shortcut("  my  address ", "1 Main Street\r\nChennai\n")]).unwrap(),
            [shortcut("my address", "1 Main Street\nChennai")]
        );
        assert!(ok(&[shortcut("a", "x")]).is_err());
        assert!(ok(&[shortcut("...", "x")]).is_err());
        assert!(ok(&[shortcut(&"a".repeat(61), "x")]).is_err());
        assert!(ok(&[shortcut("my address", " \n ")]).is_err());
        assert!(ok(&[shortcut("my address", &"a".repeat(4001))]).is_err());
        assert!(ok(&[shortcut("my address", &"ஆ".repeat(4000))]).is_ok());
        assert!(ok(&[shortcut("my address", "x"), shortcut("My address.", "y")]).is_err());
        let many: Vec<_> = (0..=MOST_SHORTCUTS)
            .map(|n| shortcut(&format!("say {n}"), "x"))
            .collect();
        assert!(ok(&many).is_err());
        assert!(ok(&many[1..]).is_ok());
    }

    #[test]
    fn words_of_the_dictionary_are_refused() {
        let word = DictionaryWord {
            heard: "exa project".into(),
            write: "Exa Project".into(),
        };
        let check = |say| checked_shortcuts(vec![shortcut(say, "x")], std::slice::from_ref(&word));
        assert!(check("Exa project").is_err());
        assert!(check("exa").is_ok());
    }

    #[test]
    fn debug_text_hides_both_sides() {
        let text = format!("{:?}", shortcut("marker one", "marker two"));
        assert!(!text.contains("marker"));
    }
}
