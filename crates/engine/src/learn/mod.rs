//! Learns a name from the one word a person corrected. The same rule holds for
//! a transcript line and for the text field a dictation was typed into.

pub mod known;
pub(crate) mod sound;

pub(crate) use known::is_known;
pub(crate) use sound::{is_alike, sound};

use md_types::{DictionaryWord, LONGEST_WORD, MOST_WORDS};
use std::ops::Range;

const SHORTEST: usize = 3;
const LONGEST: usize = 40;
/// A longer text is not compared word by word.
const MOST_COMPARED: usize = 2000;
/// Forms of one word: "report" and "reported".
const ENDINGS: &[&str] = &[
    "s", "es", "d", "ed", "ing", "er", "r", "est", "ly", "'s", "n", "en", "y",
];

/// Words that were heard for one name: "ka see" for "Kasi".
const MOST_HEARD: usize = 3;

/// The word that was corrected, and what it should be from now on. None unless
/// one place is another, similar word, and that is a name. It is only offered,
/// so a person still decides. What was heard is left empty if people also say
/// that word otherwise: "cozy" must stay, though "Kasi" is worth knowing.
pub fn corrected_word(
    before: &str,
    after: &str,
    dictionary: &[DictionaryWord],
) -> Option<DictionaryWord> {
    corrected(before, after, dictionary, &is_known)
}

/// A changed word, and whether it is surely a name that was misheard.
pub struct Change {
    pub word: DictionaryWord,
    /// If not, it may just be what they would rather say, so it is only saved
    /// when they ask for it.
    pub is_sure: bool,
}

/// Any word, or up to three together, that a person changed into another. The
/// last one, but a misheard name goes first.
pub fn changed_word(before: &str, after: &str, dictionary: &[DictionaryWord]) -> Option<Change> {
    changed(before, after, dictionary, &is_known)
}

fn changed(
    before: &str,
    after: &str,
    dictionary: &[DictionaryWord],
    is_known: &dyn Fn(&str) -> bool,
) -> Option<Change> {
    let sure = |word| Change {
        word,
        is_sure: true,
    };
    if let Some(word) = corrected(before, after, dictionary, is_known) {
        return Some(sure(word));
    }
    let old: Vec<&str> = before.split_whitespace().take(MOST_COMPARED + 1).collect();
    let new: Vec<&str> = after.split_whitespace().take(MOST_COMPARED + 1).collect();
    if old.len().max(new.len()) > MOST_COMPARED {
        return None;
    }
    let places = places(&old, &new);
    // Each alone, as if nothing else had been changed.
    let alone = |(a, b): &(Range<usize>, Range<usize>)| {
        let text = [&old[..a.start], &new[b.clone()], &old[a.end..]].concat();
        corrected(before, &text.join(" "), dictionary, is_known)
    };
    if let Some(word) = places.iter().rev().find_map(alone) {
        return Some(sure(word));
    }
    let other = |(a, b): &(Range<usize>, Range<usize>)| {
        replaced(&old[a.clone()], &new[b.clone()]).filter(|word| is_new(word, dictionary))
    };
    let word = places.iter().rev().find_map(other)?;
    Some(Change {
        word,
        is_sure: false,
    })
}

/// Where words were put in place of others. With as many words as before each
/// place is known; otherwise it is all between what stayed on both sides.
fn places(old: &[&str], new: &[&str]) -> Vec<(Range<usize>, Range<usize>)> {
    if old.len() == new.len() {
        let mut all: Vec<(Range<usize>, Range<usize>)> = vec![];
        for at in (0..old.len()).filter(|i| old[*i] != new[*i]) {
            match all.last_mut().filter(|(a, _)| a.end == at) {
                Some((a, b)) => (a.end, b.end) = (at + 1, at + 1),
                None => all.push((at..at + 1, at..at + 1)),
            }
        }
        return all;
    }
    let same = |(a, b): &(&&str, &&str)| a == b;
    let start = old.iter().zip(new).take_while(same).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev());
    let end = end.take_while(same).count();
    vec![(start..old.len() - end, start..new.len() - end)]
}

fn replaced(old: &[&str], new: &[&str]) -> Option<DictionaryWord> {
    let few = 1..=MOST_HEARD;
    if !few.contains(&old.len()) || !few.contains(&new.len()) {
        return None;
    }
    let join = |all: &[&str]| all.iter().map(|w| bare(w)).collect::<Vec<_>>().join(" ");
    let (heard, write) = (join(old), join(new));
    let (a, b) = (heard.to_lowercase(), write.to_lowercase());
    // "The", "and", "for" are in every sentence.
    let is_long = a.chars().count() > SHORTEST;
    let is_other = a != b && !one_form(&a, &b) && !one_form(&b, &a);
    (is_long && is_other && fits(&a) && fits(&b)).then_some(DictionaryWord { heard, write })
}

fn corrected(
    before: &str,
    after: &str,
    dictionary: &[DictionaryWord],
    is_known: &dyn Fn(&str) -> bool,
) -> Option<DictionaryWord> {
    let old: Vec<&str> = before.split_whitespace().take(MOST_COMPARED + 1).collect();
    let new: Vec<&str> = after.split_whitespace().take(MOST_COMPARED + 1).collect();
    if old.len().max(new.len()) > MOST_COMPARED {
        return None;
    }
    let same = |(a, b): &(&&str, &&str)| a == b;
    let start = old.iter().zip(&new).take_while(same).count();
    let (old, new) = (&old[start..], &new[start..]);
    let end = old.iter().rev().zip(new.iter().rev());
    let end = end.take_while(same).count();
    let begins = start == 0 || before_ends(before, start);
    let (old, new) = (&old[..old.len() - end], &new[..new.len() - end]);
    let [write] = new else {
        return None;
    };
    if old.is_empty() || old.len() > MOST_HEARD {
        return None;
    }
    let old: Vec<&str> = old.iter().map(|w| bare(w)).collect();
    let heard = old.join(" ");
    let write = bare(write);
    if !is_name(&heard, write, is_known) {
        return None;
    }
    // Two words that are said otherwise are hardly said like this. A capital
    // in the middle of a sentence was heard as a name, and is replaced only
    // where it has one (see `dictionary.rs`).
    let is_heard_as_name = !begins && heard.starts_with(char::is_uppercase);
    let is_said = old.len() == 1 && !is_heard_as_name && is_known(&heard.to_lowercase());
    let is_case = heard.to_lowercase() == write.to_lowercase();
    let word = DictionaryWord {
        heard: if is_said || is_case {
            String::new()
        } else {
            heard
        },
        write: write.into(),
    };
    is_new(&word, dictionary).then_some(word)
}

/// Whether a sentence ends before this word.
fn before_ends(text: &str, word: usize) -> bool {
    let last = text.split_whitespace().nth(word - 1);
    last.is_some_and(|w| w.ends_with(['.', '!', '?', ':']))
}

fn is_new(word: &DictionaryWord, dictionary: &[DictionaryWord]) -> bool {
    let (heard, write) = (word.heard.to_lowercase(), word.write.to_lowercase());
    let known = |w: &DictionaryWord| {
        let is_heard = |side: &str| !heard.is_empty() && side.to_lowercase() == heard;
        let is_there = heard.is_empty() && w.write.to_lowercase() == write;
        w.examples().any(is_heard) || is_heard(&w.write) || is_there
    };
    dictionary.len() < MOST_WORDS && !dictionary.iter().any(known)
}

fn is_name(heard: &str, write: &str, is_known: &dyn Fn(&str) -> bool) -> bool {
    let differs = heard != write;
    let is_capital = write.chars().any(char::is_uppercase);
    let (heard, write) = (heard.to_lowercase(), write.to_lowercase());
    let joined = heard.replace(' ', "");
    let (written_known, heard_known) = (is_known(&write), is_known(&heard));
    let is_two = heard.contains(' ');
    fits(&heard)
        && fits(&write)
        && differs
        && !one_form(&heard, &write)
        && !one_form(&write, &heard)
        && is_alike(&joined, &write)
        && (!written_known || is_capital && !heard_known && !is_two && joined != write)
}

fn fits(word: &str) -> bool {
    let letters = word.chars().count();
    let is_word = word
        .chars()
        .all(|c| c.is_alphabetic() || c == ' ' || crate::dictionary::is_sign(c));
    is_word && (SHORTEST..=LONGEST.min(LONGEST_WORD)).contains(&letters)
}

/// Whether `a` is `b` with an ending.
fn one_form(a: &str, b: &str) -> bool {
    let end = a.strip_prefix(b.strip_suffix('e').unwrap_or(b));
    a.strip_prefix(b)
        .or(end)
        .is_some_and(|end| ENDINGS.contains(&end))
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
            // Signs, or the capital of an ordinary word.
            ("ask Karthik", "ask Karthik."),
            ("the form is", "The form is"),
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
            ("a form from there now", "Karthik"),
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
    fn any_other_changed_word_is_asked_about() {
        let known = |w: &str| KNOWN.contains(&w);
        let change = |before: &str, after: &str| {
            let found = changed(before, after, &[], &known)?;
            Some((found.word.heard, found.word.write, found.is_sure))
        };
        let of = |a: &str, b: &str, sure| Some((a.into(), b.into(), sure));
        for (before, after, wanted) in [
            // As before, and also where more was changed.
            ("Ask Kartik.", "Ask Karthik.", of("Kartik", "Karthik", true)),
            (
                "Ask Kartik on Monday",
                "Ask Karthik on Tuesday",
                of("Kartik", "Karthik", true),
            ),
            ("Ask Kartik.", "Ask Priya.", of("Kartik", "Priya", false)),
            ("the form is", "the from is", of("form", "from", false)),
            (
                "come on Monday please",
                "come on Tuesday morning please",
                of("Monday", "Tuesday morning", false),
            ),
            (
                "a green house by the lake",
                "a green boat by the river",
                of("lake", "river", false),
            ),
            // Nothing to replace elsewhere.
            ("the plan", "this plan", None),
            ("I reportd it", "I reportds it", None),
            ("pay 4500", "pay 4600", None),
            ("the form", "the Form.", None),
            ("Ask Asha now", "Ask now", None),
            ("Ask Asha", "Ask Asha now", None),
            ("one two three four five", "a whole new sentence here", None),
        ] {
            assert_eq!(change(before, after), wanted, "{before} -> {after}");
        }
        let there = DictionaryWord {
            heard: "form".into(),
            write: "from".into(),
        };
        assert!(changed("the form is", "the from is", &[there], &known).is_none());
    }

    #[test]
    fn a_name_is_learned_however_it_was_heard() {
        for heard in ["Cassie", "Casey", "Kasey", "Kashi", "Ka see", "Casi"] {
            assert_eq!(
                learned(&format!("My name, {heard}."), "My name, kasi."),
                pair(heard, "kasi")
            );
        }
        // People say that word, so it is not replaced everywhere.
        let known = |w: &str| w == "cozy";
        for (before, heard) in [("I am cozy.", ""), ("Cozy.", ""), ("I am Cozy.", "Cozy")] {
            let after = before.replace("cozy", "Kasi").replace("Cozy", "Kasi");
            let found = corrected(before, &after, &[], &known).unwrap();
            assert_eq!((&*found.heard, &*found.write), (heard, "Kasi"));
        }
        assert_eq!(learned("Ask Kasi.", "Ask kasi."), pair("", "kasi"));
        assert_eq!(learned("ask karthik", "ask Karthik"), pair("", "Karthik"));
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
        let case = |d: &[DictionaryWord]| corrected("kasi", "Kasi", d, &|_| false);
        assert!(case(&[word("", "Asha")]).is_some());
        assert!(case(&[word("", "Kasi")]).is_none());
    }
}
