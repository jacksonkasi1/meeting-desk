//! Puts stored texts in the place of the words a person chose for them. While
//! the rules and a text model work on the rest, a mark stands there, so that
//! nothing changes a stored text.

use md_types::{phrase_words, VoiceShortcut};
use zeroize::Zeroizing;

/// For people who say what they want done. A single word needs it.
const ASK: &[&str] = &["insert", "paste"];
const PAUSES: &[&str] = &["uh", "uhm", "um", "umm"];
/// Nobody says or writes this. It looks like a name, so rules and models leave
/// it as it is. Two letters follow it.
const MARK: &str = "Qxz";
const LETTERS: usize = 26;

/// The texts set aside, in the order in which they were said.
#[derive(Default)]
pub struct Stored(Vec<Zeroizing<String>>);

struct Phrase<'a> {
    words: Vec<String>,
    write: &'a str,
}

pub fn set_aside(heard: &str, shortcuts: &[VoiceShortcut]) -> (String, Stored) {
    let mut stored = Stored::default();
    if shortcuts.is_empty() || heard.contains(MARK) {
        return (heard.to_owned(), stored);
    }
    let mut phrases: Vec<Phrase> = shortcuts
        .iter()
        .map(|s| Phrase {
            words: phrase_words(&s.say),
            write: &s.write,
        })
        .filter(|p| !p.words.is_empty())
        .collect();
    phrases.sort_by_key(|p| std::cmp::Reverse(p.words.len()));

    let words: Vec<&str> = heard.split_whitespace().collect();
    let mut out: Vec<String> = vec![];
    let mut at = 0;
    while at < words.len() {
        let asks = ASK.contains(&&*core(words[at]));
        let from = at + usize::from(asks);
        let whole = |to: usize| only_pauses(&words[..at]) && only_pauses(&words[to..]);
        let found = phrases.iter().find_map(|p| {
            let to = p.end(&words, from)?;
            (p.words.len() > 1 || asks || whole(to)).then_some((p, to))
        });
        match found.filter(|_| stored.0.len() < LETTERS * LETTERS) {
            Some((phrase, to)) if whole(to) => {
                stored.0.push(Zeroizing::new(phrase.write.to_owned()));
                return (mark(0), stored);
            }
            Some((phrase, to)) => {
                let last = words[to - 1];
                let signs = &last[last.trim_end_matches(['.', ',', '!', '?', ';', ':']).len()..];
                out.push(format!("{}{signs}", mark(stored.0.len())));
                stored.0.push(Zeroizing::new(phrase.write.to_owned()));
                at = to;
            }
            None => {
                out.push(words[at].to_owned());
                at += 1;
            }
        }
    }
    if stored.0.is_empty() {
        return (heard.to_owned(), stored);
    }
    (out.join(" "), stored)
}

impl Phrase<'_> {
    /// Where it ends if it begins here. Speech recognition puts signs into it
    /// wherever a person breathes.
    fn end(&self, words: &[&str], from: usize) -> Option<usize> {
        let mut at = from;
        for (n, wanted) in self.words.iter().enumerate() {
            while n > 0 && words.get(at).is_some_and(|w| is_pause(w)) {
                at += 1;
            }
            let word = words.get(at)?;
            if core(word) != *wanted {
                return None;
            }
            at += 1;
        }
        Some(at)
    }
}

impl Stored {
    /// Each mark once and in order, so that every text gets its own place.
    pub fn are_kept(&self, text: &str) -> bool {
        let mut rest = text;
        let all = (0..self.0.len()).all(|n| match rest.split_once(&mark(n)) {
            Some((before, after)) => {
                rest = after;
                !before.contains(MARK)
            }
            None => false,
        });
        all && !rest.contains(MARK)
    }

    pub fn put_back(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        for (n, stored) in self.0.iter().enumerate() {
            let Some((before, after)) = rest.split_once(&mark(n)) else {
                continue;
            };
            out.push_str(before);
            out.push_str(stored);
            let signs = after.len() - after.trim_start_matches(['.', ',']).len();
            // Nothing else was said: this is all a person wants there. A text
            // of several lines, such as an address, ends without a sign too.
            let alone = self.0.len() == 1 && before.is_empty() && signs == after.len();
            let ends = stored.ends_with(['.', ',', '!', '?', ';', ':', '।']);
            let is_block = stored.contains('\n');
            rest = if alone || ends || is_block {
                &after[signs..]
            } else {
                after
            };
        }
        out.push_str(rest);
        out
    }

    pub fn without_marks(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for n in 0..self.0.len() {
            out = out.replace(&mark(n), "");
        }
        // The signs that stood after them say nothing by themselves.
        let words = out.split_whitespace();
        let words = words.filter(|w| !w.chars().all(|c| c.is_ascii_punctuation() && c != '/'));
        words.collect::<Vec<_>>().join(" ")
    }
}

fn mark(n: usize) -> String {
    let letter = |n: usize| char::from(b'a' + (n % LETTERS) as u8);
    format!("{MARK}{}{}", letter(n / LETTERS), letter(n))
}

fn core(word: &str) -> String {
    phrase_words(word).pop().unwrap_or_default()
}

fn is_pause(word: &str) -> bool {
    PAUSES.contains(&&*core(word))
}

fn only_pauses(words: &[&str]) -> bool {
    words.iter().all(|w| is_pause(w))
}
