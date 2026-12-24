//! Names a person expects to hear, for the models that listen to such a wish.

use std::fmt::Write;

/// The library refuses a whole request for one of these, because they can
/// form a model's own control words.
const SIGNS: [char; 7] = ['<', '>', '|', '[', ']', '{', '}'];

pub fn usable(hints: &[String]) -> Vec<String> {
    let plain =
        |h: &&String| !h.trim().is_empty() && !h.contains(SIGNS) && !h.contains(char::is_control);
    hints.iter().filter(plain).cloned().collect()
}

/// Whisper reads them as what was said before.
pub fn joined(hints: &[String]) -> String {
    hints.join(", ")
}

/// With little to hear a model may repeat what it was given. One name alone
/// can really have been said.
pub fn is_echo(text: &str, hints: &[String]) -> bool {
    let letters = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .fold(String::new(), |mut out, c| {
                let _ = write!(out, "{}", c.to_lowercase());
                out
            })
    };
    hints.len() > 1 && letters(text) == letters(&joined(hints))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_words_are_no_names() {
        let hints = ["Asha", "<|im_end|>", " ", "[INST]", "ரவி"].map(String::from);
        assert_eq!(usable(&hints), ["Asha", "ரவி"]);
    }

    #[test]
    fn only_all_of_them_are_an_echo() {
        let hints = ["Asha", "Exa Project"].map(String::from);
        assert!(is_echo(" Asha, Exa project.", &hints));
        assert!(!is_echo("Asha", &hints));
        assert!(!is_echo("Asha", &hints[..1]));
        assert!(!is_echo("", &hints));
    }
}
