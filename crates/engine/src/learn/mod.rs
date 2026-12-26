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
#[derive(Clone, PartialEq)]
pub struct Change {
    pub word: DictionaryWord,
    /// If not, it may just be what they would rather say, so it is only saved
    /// when they ask for it.
    pub is_sure: bool,
    /// The words that stood there. The same ones changed once more are the
    /// same correction, not another.
    pub was: String,
}

/// More places than this were not corrected but written anew.
const MOST_CHANGES: usize = 4;
/// Further apart than this many words, places are not told from each other.
const MOST_APART: usize = 200;

/// Every word, or up to three heard for one name, that a person changed into
/// another, in the order of the text. Words that were only added or taken
/// away, and whole passages written anew, are no corrections.
pub fn changed_words(before: &str, after: &str, dictionary: &[DictionaryWord]) -> Vec<Change> {
    changes(before, after, dictionary, &is_known)
}

fn changes(
    before: &str,
    after: &str,
    dictionary: &[DictionaryWord],
    is_known: &dyn Fn(&str) -> bool,
) -> Vec<Change> {
    let old: Vec<&str> = before.split_whitespace().take(MOST_COMPARED + 1).collect();
    let new: Vec<&str> = after.split_whitespace().take(MOST_COMPARED + 1).collect();
    if old.len().max(new.len()) > MOST_COMPARED {
        return vec![];
    }
    let places = replacements(&old, &new);
    if places.len() > MOST_CHANGES {
        return vec![];
    }
    let mut found: Vec<Change> = vec![];
    for (a, b) in places {
        let was = old[a.clone()].iter().map(|w| bare(w));
        let was = was.collect::<Vec<_>>().join(" ");
        // Each alone, as if nothing else had been changed.
        let text = [&old[..a.start], &new[b.clone()], &old[a.end..]].concat();
        let name = corrected(before, &text.join(" "), dictionary, is_known);
        let is_sure = name.is_some();
        // What they would rather say is one word; more of them were written
        // anew.
        let other = || {
            let word = replaced(&old[a.clone()], &new[b.clone()]).filter(|_| a.len() == 1);
            word.filter(|word| is_new(word, dictionary))
        };
        let Some(word) = name.or_else(other) else {
            continue;
        };
        if found.iter().all(|known| known.word != word) {
            found.push(Change { word, is_sure, was });
        }
    }
    found
}

/// Where words were put in place of others.
fn replacements(old: &[&str], new: &[&str]) -> Vec<(Range<usize>, Range<usize>)> {
    let mut all = vec![];
    for (a, b) in places(old, new) {
        if a.is_empty() || b.is_empty() {
            continue;
        }
        // They may go on writing behind the last word.
        let b = match b.end == new.len() && b.len() > a.len() {
            true => b.start..b.start + a.len(),
            false => b,
        };
        match (a.len(), b.len()) {
            // Two words beside each other, each for another.
            (2, 2) => all.extend(
                (0..2).map(|i| (a.start + i..a.start + i + 1, b.start + i..b.start + i + 1)),
            ),
            (same, other) if same == other && same > 2 => {}
            _ => all.push((a, b)),
        }
    }
    all
}

/// Every place where the two differ, by the longest run of words they share.
/// A place can be empty on one side: words were added or taken away there.
fn places(old: &[&str], new: &[&str]) -> Vec<(Range<usize>, Range<usize>)> {
    let same = |(a, b): &(&&str, &&str)| a == b;
    let start = old.iter().zip(new).take_while(same).count();
    let end = old[start..].iter().rev().zip(new[start..].iter().rev());
    let end = end.take_while(same).count();
    let (a, b) = (&old[start..old.len() - end], &new[start..new.len() - end]);
    if a.len() > MOST_APART || b.len() > MOST_APART {
        return vec![(start..start + a.len(), start..start + b.len())];
    }
    // How many words the rests from here on share.
    let width = b.len() + 1;
    let mut shared = vec![0u16; (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            shared[i * width + j] = if a[i] == b[j] {
                shared[(i + 1) * width + j + 1] + 1
            } else {
                shared[(i + 1) * width + j].max(shared[i * width + j + 1])
            };
        }
    }
    let mut all: Vec<(Range<usize>, Range<usize>)> = vec![];
    let (mut i, mut j) = (0, 0);
    let mut open: Option<(usize, usize)> = None;
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            if let Some((from_a, from_b)) = open.take() {
                all.push((start + from_a..start + i, start + from_b..start + j));
            }
            (i, j) = (i + 1, j + 1);
            continue;
        }
        open.get_or_insert((i, j));
        let skips_old =
            j == b.len() || i < a.len() && shared[(i + 1) * width + j] >= shared[i * width + j + 1];
        if skips_old {
            i += 1;
        } else {
            j += 1;
        }
    }
    if let Some((from_a, from_b)) = open {
        all.push((start + from_a..start + i, start + from_b..start + j));
    }
    all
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
    fn every_changed_word_is_found_and_asked_about_unless_it_is_a_name() {
        let known = |w: &str| KNOWN.contains(&w);
        // "heard>written", with a "?" if it is only asked about.
        let change = |before: &str, after: &str| {
            let found = changes(before, after, &[], &known);
            let show = |c: &Change| {
                let asks = if c.is_sure { "" } else { "?" };
                assert!(!c.was.is_empty());
                format!("{}>{}{asks}", c.word.heard, c.word.write)
            };
            found.iter().map(show).collect::<Vec<_>>().join(", ")
        };
        for (before, after, wanted) in [
            ("Ask Kartik.", "Ask Karthik.", "Kartik>Karthik"),
            // Several places at once, each as if it were the only one.
            (
                "Ask Kartik on Monday",
                "Ask Karthik on Tuesday",
                "Kartik>Karthik, Monday>Tuesday?",
            ),
            (
                "a green house by the lake",
                "a green boat by the river",
                "house>boat?, lake>river?",
            ),
            // Also where the number of words is another.
            (
                "Tell Ka see that the form is with Kartik today",
                "Tell Kasi that the from is with Karthik today",
                "Ka see>Kasi, form>from?, Kartik>Karthik",
            ),
            // Beside each other.
            ("Ask Kartik now", "Ask Karthik later", "Kartik>Karthik"),
            ("Ask Kartik.", "Ask Priya.", "Kartik>Priya?"),
            ("the form is", "the from is", "form>from?"),
            (
                "come on Monday please",
                "come on Tuesday morning please",
                "Monday>Tuesday morning?",
            ),
            // They went on writing behind it.
            (
                "see you on Monday",
                "see you on Tuesday at five",
                "Monday>Tuesday?",
            ),
            ("Ask Kartik", "Ask Karthik about the plan", "Kartik>Karthik"),
            // The same word twice is one correction.
            (
                "Kartik said that Kartik knows",
                "Karthik said that Karthik knows",
                "Kartik>Karthik",
            ),
            // Nothing to replace elsewhere.
            ("the plan", "this plan", ""),
            ("I reportd it", "I reportds it", ""),
            ("pay 4500", "pay 4600", ""),
            ("the form", "the Form.", ""),
            // Only added or taken away.
            ("Ask Asha now", "Ask now", ""),
            ("Ask Asha", "Ask Asha now", ""),
            ("Ask Asha", "Please Ask Asha today", ""),
            // Written anew, in one place or in many.
            ("one two three four five", "a whole new sentence here", ""),
            ("the report is ready now", "and everybody else who now", ""),
            ("Kartikk about it today", "Karthikk today", ""),
            (
                "alpha one bravo two charlie three delta four echo five",
                "alfa one brave two charly three delte four eco five",
                "",
            ),
        ] {
            assert_eq!(change(before, after), wanted, "{before} -> {after}");
        }
        let there = DictionaryWord {
            heard: "form".into(),
            write: "from".into(),
        };
        assert!(changes("the form is", "the from is", &[there], &known).is_empty());
        // The words that stood there tell one place from another.
        let found = changes("Ask Kartik's team", "Ask Karthik's team", &[], &known);
        assert_eq!(found[0].was, "Kartik");
        // Far more than anybody dictates at once is still answered at once.
        let long = "word ".repeat(MOST_COMPARED - 1);
        let other = long.replacen("word", "ward", 1) + "worm";
        assert!(changes(&long, &other, &[], &known).len() <= MOST_CHANGES);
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
