//! Finds what was nearly heard as a word of the dictionary: "RK Mina Ram" for
//! "RK Meenaram". Only where a person turned it on, because it can be wrong.

use super::Dictionary;
use crate::learn::sound::{distance, sound};
use std::ops::Range;

/// Letters of the shortest name that is found like this. Shorter ones are
/// close to too many others.
const SHORTEST: usize = 5;
/// One letter in so many may differ.
const LETTERS_PER_CHANGE: usize = 5;

/// A name or an example, as it is compared.
struct Wanted<'a> {
    write: &'a str,
    /// Its sound without spaces.
    sound: String,
    words: usize,
}

struct Best<'a> {
    write: &'a str,
    apart: usize,
    /// Words more or less than wanted.
    uneven: usize,
    /// Of the text.
    range: Range<usize>,
    last: usize,
}

impl Dictionary {
    /// In doubt a phrase stays: if it is all ordinary words, or if two names
    /// are equally close.
    pub(super) fn with_similar(&self, text: &str, is_known: &dyn Fn(&str) -> bool) -> String {
        let wanted: Vec<Wanted> = self.entries.iter().filter_map(wanted).collect();
        if wanted.is_empty() {
            return text.to_owned();
        }
        let words = words(text);
        let mut out = String::with_capacity(text.len());
        let (mut at, mut copied) = (0, 0);
        while at < words.len() {
            match self.closest(text, &words, at, &wanted, is_known) {
                Some(best) => {
                    out.push_str(&text[copied..best.range.start]);
                    out.push_str(best.write);
                    copied = best.range.end;
                    at = best.last + 1;
                }
                None => at += 1,
            }
        }
        out.push_str(&text[copied..]);
        out
    }

    fn closest<'a>(
        &self,
        text: &str,
        words: &[Range<usize>],
        at: usize,
        wanted: &[Wanted<'a>],
        is_known: &dyn Fn(&str) -> bool,
    ) -> Option<Best<'a>> {
        let most = wanted.iter().map(|w| w.words).max()? + 1;
        let mut best: Option<Best> = None;
        let mut is_one = true;
        for last in at..words.len().min(at + most) {
            if last > at && !is_joined(&text[words[last - 1].end..words[last].start]) {
                break;
            }
            let range = words[at].start..words[last].end;
            let said = &text[range.clone()];
            let (heard, count) = (sound_of(said), last - at + 1);
            for w in wanted {
                let uneven = count.abs_diff(w.words);
                let letters = w.sound.chars().count();
                let begins_alike = heard.chars().next() == w.sound.chars().next();
                if uneven > 1 || !begins_alike || heard.len().abs_diff(w.sound.len()) > letters {
                    continue;
                }
                let apart = distance(&heard, &w.sound);
                if apart > letters / LETTERS_PER_CHANGE {
                    continue;
                }
                let rank = |b: &Best| (b.apart, b.uneven);
                match best.as_ref().map(rank) {
                    Some(old) if old < (apart, uneven) => {}
                    Some(old) if old == (apart, uneven) => {
                        is_one &= best.as_ref().is_some_and(|b| b.write == w.write);
                    }
                    _ => {
                        is_one = true;
                        best = Some(Best {
                            write: w.write,
                            apart,
                            uneven,
                            range: range.clone(),
                            last,
                        });
                    }
                }
            }
        }
        let best = best.filter(|_| is_one)?;
        let said = &text[best.range.clone()];
        // A name of the dictionary is right already, also inside the phrase.
        let is_mine = self.names.iter().any(|n| contains(said, n));
        let is_ordinary = || said.split([' ', '-']).all(|w| w.is_empty() || is_known(w));
        (!is_mine && !is_ordinary()).then_some(best)
    }
}

fn wanted(entry: &super::Entry) -> Option<Wanted<'_>> {
    let from: String = entry.from.iter().collect();
    let sound = sound_of(&from);
    let fits = from.is_ascii()
        && sound.len() >= SHORTEST
        && entry.to.contains(char::is_uppercase)
        && from.chars().all(|c| c.is_ascii_alphabetic() || c == ' ');
    fits.then(|| Wanted {
        write: &entry.to,
        sound,
        words: from.split(' ').count(),
    })
}

/// Where the words lie, without the signs around them.
fn words(text: &str) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = vec![];
    for (at, c) in text.char_indices() {
        if !c.is_alphanumeric() && !super::is_sign(c) {
            continue;
        }
        let end = at + c.len_utf8();
        match out.last_mut() {
            Some(last) if last.end == at => last.end = end,
            _ => out.push(at..end),
        }
    }
    out
}

/// Nothing but a space or a hyphen: a phrase does not cross a comma.
fn is_joined(gap: &str) -> bool {
    matches!(gap, " " | "-")
}

fn sound_of(phrase: &str) -> String {
    let joined: String = phrase.chars().filter(|c| c.is_alphanumeric()).collect();
    sound(&joined)
}

fn contains(said: &str, name: &str) -> bool {
    said.to_lowercase().contains(&name.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use md_types::DictionaryWord;

    const KNOWN: &[&str] = &[
        "ask", "the", "meaner", "is", "around", "extra", "project", "about", "ram", "and", "very",
        "shy", "room", "robert", "case", "a", "to", "today",
    ];

    fn written(words: &[(&str, &str)], said: &str) -> String {
        let words: Vec<_> = words
            .iter()
            .map(|(heard, write)| DictionaryWord {
                heard: (*heard).into(),
                write: (*write).into(),
            })
            .collect();
        let d = Dictionary::new(&words);
        d.with_similar(&d.apply(said), &|w| KNOWN.contains(&&*w.to_lowercase()))
    }

    const MINE: &[(&str, &str)] = &[
        ("RKS meaner, AK Mina Rom, AK is me around", "RK Meenaram"),
        ("Robert Golsey", "Robert Kolsi"),
        ("", "Exa Project"),
    ];

    #[test]
    fn what_was_nearly_heard_is_corrected() {
        for (said, right) in [
            ("Ask RK Mina Ram today.", "Ask RK Meenaram today."),
            ("RK Meena Ram, please", "RK Meenaram, please"),
            ("Ask AK Mina Ram about it", "Ask RK Meenaram about it"),
            (
                "RK Minaram and Robert Golsi",
                "RK Meenaram and Robert Kolsi",
            ),
            ("the Eksa project", "the Exa Project"),
        ] {
            assert_eq!(written(MINE, said), right, "{said}");
        }
    }

    #[test]
    fn anything_else_stays() {
        for said in [
            "the extra project",
            "The meaner is around and very shy.",
            "Ask Ram about the room",
            "RK, Mina, Ram",
            "RK Meenaram and Robert Kolsi",
            "Exa Project",
            "கோவை RK",
            "",
        ] {
            assert_eq!(written(MINE, said), said);
        }
        // Two names that are equally close.
        let two = &[("", "Karthika"), ("", "Karthike")];
        assert_eq!(written(two, "Karthiko came"), "Karthiko came");
    }

    #[test]
    fn a_full_dictionary_takes_little_time() {
        let words: Vec<_> = (0..500u32)
            .map(|n| {
                let letter = |d: u32| char::from(b'a' + (n / d % 26) as u8);
                DictionaryWord {
                    heard: String::new(),
                    write: format!("Na{}{} Meenaram{}", letter(26), letter(1), letter(3)),
                }
            })
            .collect();
        let d = Dictionary::new(&words);
        let text = "Nobody knew that Natalie had never seen anything like it before ".repeat(20);
        let began = std::time::Instant::now();
        d.with_similar(&text, &|_| false);
        assert!(began.elapsed() < std::time::Duration::from_secs(1));
    }
}
