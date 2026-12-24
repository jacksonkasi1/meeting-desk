//! Learns a name from the one word a person corrected. The same rule holds for
//! a transcript line and for the text field a dictation was typed into.

mod known;
mod sound;

pub(crate) use known::is_known;
pub(crate) use sound::{is_alike, sound};

use md_types::{DictionaryWord, LONGEST_WORD, MOST_WORDS};

const SHORTEST: usize = 3;
const LONGEST: usize = 40;
/// A longer text is not compared word by word.
const MOST_COMPARED: usize = 2000;
/// Forms of one word: "report" and "reported".
const ENDINGS: &[&str] = &[
    "s", "es", "d", "ed", "ing", "er", "r", "est", "ly", "'s", "n", "en", "y",
];

/// The word that was corrected, and what it should be from now on. None unless
/// exactly one word is another, similar one, and it is safe to always replace
/// it: "form" and "from" are both words people say.
pub fn corrected_word(
    before: &str,
    after: &str,
    dictionary: &[DictionaryWord],
) -> Option<DictionaryWord> {
    corrected(before, after, dictionary, &is_known)
}

fn corrected(
    before: &str,
    after: &str,
    dictionary: &[DictionaryWord],
    is_known: &dyn Fn(&str) -> bool,
) -> Option<DictionaryWord> {
    let old: Vec<&str> = before.split_whitespace().take(MOST_COMPARED + 1).collect();
    let new: Vec<&str> = after.split_whitespace().take(MOST_COMPARED + 1).collect();
    if old.len() != new.len() || old.len() > MOST_COMPARED {
        return None;
    }
    let mut changed = old.iter().zip(&new).filter(|(a, b)| a != b);
    let (heard, write) = changed.next()?;
    if changed.next().is_some() {
        return None;
    }
    let (heard, write) = (bare(heard), bare(write));
    let word = DictionaryWord {
        heard: heard.into(),
        write: write.into(),
    };
    (is_new(&word, dictionary) && is_name(&word, is_known)).then_some(word)
}

fn is_new(word: &DictionaryWord, dictionary: &[DictionaryWord]) -> bool {
    let known = |w: &DictionaryWord| {
        let is = |side: &str| side.to_lowercase() == word.heard.to_lowercase();
        is(&w.heard) || is(&w.write)
    };
    dictionary.len() < MOST_WORDS && !dictionary.iter().any(known)
}

fn is_name(word: &DictionaryWord, is_known: &dyn Fn(&str) -> bool) -> bool {
    let (heard, write) = (word.heard.to_lowercase(), word.write.to_lowercase());
    let fits = |w: &str| {
        let letters = w.chars().count();
        let is_word = w
            .chars()
            .all(|c| c.is_alphabetic() || crate::dictionary::is_sign(c));
        is_word && (SHORTEST..=LONGEST.min(LONGEST_WORD)).contains(&letters)
    };
    let one_form = |a: &str, b: &str| {
        let end = a.strip_prefix(b.strip_suffix('e').unwrap_or(b));
        a.strip_prefix(b)
            .or(end)
            .is_some_and(|end| ENDINGS.contains(&end))
    };
    let is_capital = word.write.chars().any(char::is_uppercase);
    fits(&heard)
        && fits(&write)
        && heard != write
        && !one_form(&heard, &write)
        && !one_form(&write, &heard)
        && is_alike(&heard, &write)
        && !is_known(&heard)
        && (is_capital || !is_known(&write))
}

fn bare(word: &str) -> &str {
    let is_mark = |c: char| crate::dictionary::is_sign(c);
    let word = word.trim_matches(|c: char| !c.is_alphanumeric() && !is_mark(c));
    let end = ["'s", "’s"].iter().find_map(|s| word.strip_suffix(s));
    end.unwrap_or(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KNOWN: &[&str] = &[
        "form", "from", "rows", "their", "there", "meat", "meet", "the", "colour", "color",
    ];

    fn learned(before: &str, after: &str) -> Option<(String, String)> {
        let known = |w: &str| KNOWN.contains(&w);
        corrected(before, after, &[], &known).map(|w| (w.heard, w.write))
    }

    fn pair(heard: &str, write: &str) -> Option<(String, String)> {
        Some((heard.into(), write.into()))
    }

    #[test]
    fn one_corrected_name_is_learned() {
        assert_eq!(
            learned("Ask Kartik, please.", "Ask Karthik, please."),
            pair("Kartik", "Karthik")
        );
        assert_eq!(
            learned("Kartik's plan", "Karthik's plan"),
            pair("Kartik", "Karthik")
        );
        assert_eq!(
            learned("use kubectel now", "use kubectl now"),
            pair("kubectel", "kubectl")
        );
        assert_eq!(learned("ஆசா வந்தாள்", "ஆஷா வந்தாள்"), pair("ஆசா", "ஆஷா"));
    }

    #[test]
    fn other_changes_teach_nothing() {
        for (before, after) in [
            ("Ask Asha.", "Ask Asha."),
            // Capitals and signs only.
            ("ask karthik", "ask Karthik"),
            ("Ask Karthik", "Ask Karthik!"),
            // Another form of the word.
            ("He reportd it", "He reportds it"),
            ("Exa plan", "Exas plan"),
            // Words people say.
            ("the form is", "the from is"),
            ("over their", "over there"),
            ("the rows", "the Rose"),
            ("teh plan", "the plan"),
            // Not alike.
            ("Ask Kartik", "Ask Priya"),
            ("Ask Kartik", "Ask somebody"),
            // Not one word for another.
            ("Ask Kartik now", "Ask Karthik later"),
            ("Ask Kartik", "Ask Karthik now"),
            ("Ask Kartik", "Ask"),
            ("", "Karthik"),
            // Too short, or no word.
            ("to Al", "to El"),
            ("pay 4500", "pay 4600"),
            ("see a1b2", "see a1b3"),
        ] {
            assert_eq!(learned(before, after), None, "{before} -> {after}");
        }
        let long = "a".repeat(41);
        assert_eq!(learned(&long, &format!("{long}b")), None);
    }

    #[test]
    fn a_word_of_the_dictionary_is_not_offered_again() {
        let word = |heard: &str, write: &str| DictionaryWord {
            heard: heard.into(),
            write: write.into(),
        };
        let learned = |d: &[DictionaryWord]| corrected("Kartik", "Karthik", d, &|_| false);
        assert!(learned(&[word("", "Karthik")]).is_some());
        assert!(learned(&[word("kartik", "Karthick")]).is_none());
        assert!(learned(&[word("", "Kartik")]).is_none());
        assert!(learned(&vec![word("", "x"); MOST_WORDS]).is_none());
    }
}
