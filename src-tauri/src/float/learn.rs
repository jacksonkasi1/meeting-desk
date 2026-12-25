//! Notices that a person corrects one word right after it was typed for them.
//! It looks only at the words we typed ourselves, for a short time, and keeps
//! nothing but the one pair of words, which is then offered.

use md_types::DictionaryWord;
use std::time::Duration;
use zeroize::Zeroizing;

/// How long it looks, and how often.
const LONGEST: Duration = Duration::from_secs(30);
pub const EVERY: Duration = Duration::from_millis(250);
/// Looks without a change after which the correction is finished: two seconds, as an
/// unfinished word must not be saved.
const CALM: usize = 8;
/// A corrected word can be this much longer. In UTF-16 units.
const LONGER: usize = 40;
/// A longer text is not looked at.
const MOST: usize = 4000;
/// The cursor follows a moment after the text.
const TRIES: usize = 8;

/// A text field of another app. Places are counted in UTF-16 units.
pub trait Reader {
    /// It still has the cursor, and is no password field. To be asked before
    /// anything is read.
    fn is_there(&self) -> bool;
    fn cursor(&self) -> Option<usize>;
    fn length(&self) -> Option<usize>;
    fn text(&self, from: usize, length: usize) -> Option<Zeroizing<String>>;
}

/// `next` waits for [`EVERY`] and says whether to go on. `rule` gets the words
/// before and after.
pub fn corrected(
    field: &dyn Reader,
    typed: &str,
    mut next: impl FnMut() -> bool,
    rule: impl Fn(&str, &str) -> Option<DictionaryWord>,
) -> Option<DictionaryWord> {
    let length = typed.encode_utf16().count();
    let words = typed.split_whitespace().count();
    if length > MOST || words == 0 {
        return None;
    }
    let (from, whole) = (0..TRIES).find_map(|n| {
        if n > 0 && !next() {
            return None;
        }
        place(field, typed, length)
    })?;
    let mut last = Zeroizing::new(typed.to_owned());
    // As they corrected it so far. Many send a message right after that.
    let mut found = None;
    let mut calm = 0;
    let looks = LONGEST.as_millis() / EVERY.as_millis();
    for _ in 0..looks {
        if !next() || !field.is_there() {
            return found;
        }
        let Some(text) = ours(field, from, length, whole) else {
            return found;
        };
        // They may go on writing behind it.
        let text = Zeroizing::new(first_words(&text, words).trim().to_owned());
        calm = if text == last { calm + 1 } else { 0 };
        // Empty once it was sent, or while they write it anew.
        if calm == 0 && !text.is_empty() {
            found = rule(typed, &text);
        }
        last = text;
        if calm >= CALM && found.is_some() {
            return found;
        }
    }
    found
}

/// What stands now where we typed.
fn ours(field: &dyn Reader, from: usize, length: usize, whole: usize) -> Option<Zeroizing<String>> {
    // What was added, wherever that is, moves the end.
    let now = field.length()?;
    let end = (length + now).saturating_sub(whole);
    let end = end.min(length + LONGER).min(now.saturating_sub(from));
    match end {
        0 => Some(Zeroizing::default()),
        _ => field.text(from, end),
    }
}

/// Where our text begins, and how long everything is. None unless exactly our
/// text ends at the cursor.
fn place(field: &dyn Reader, typed: &str, length: usize) -> Option<(usize, usize)> {
    if !field.is_there() {
        return None;
    }
    let from = field.cursor()?.checked_sub(length)?;
    let whole = field.length()?;
    let ours = field.text(from, length)?;
    let same = ours.chars().map(plain).eq(typed.chars().map(plain));
    same.then_some((from, whole))
}

/// Pages keep some spaces as others, and macOS bends quotes.
fn plain(c: char) -> char {
    match c {
        '\u{a0}' | '\n' => ' ',
        '‘' | '’' => '\'',
        '“' | '”' => '"',
        _ => c,
    }
}

fn first_words(text: &str, count: usize) -> &str {
    let last = text.split_whitespace().nth(count - 1);
    match last {
        Some(word) => {
            let end = word.as_ptr() as usize - text.as_ptr() as usize + word.len();
            &text[..end]
        }
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use md_engine::corrected_word;
    use std::cell::{Cell, RefCell};

    /// A field in which something else stands at each look.
    struct Fake {
        states: Vec<&'static str>,
        at: Cell<usize>,
        /// Gone, or a password field, from this look on.
        until: usize,
        most_read: Cell<usize>,
        read: RefCell<usize>,
    }

    impl Fake {
        fn now(&self) -> Vec<u16> {
            let at = self.at.get().min(self.states.len() - 1);
            self.states[at].encode_utf16().collect()
        }
    }

    impl Reader for Fake {
        fn is_there(&self) -> bool {
            self.at.get() < self.until
        }
        fn cursor(&self) -> Option<usize> {
            Some(self.now().len())
        }
        fn length(&self) -> Option<usize> {
            Some(self.now().len())
        }
        fn text(&self, from: usize, length: usize) -> Option<Zeroizing<String>> {
            assert!(self.is_there(), "it reads what it must not");
            *self.read.borrow_mut() += 1;
            self.most_read.set(self.most_read.get().max(length));
            let all = self.now();
            let part = all.get(from..from + length)?;
            Some(Zeroizing::new(String::from_utf16(part).unwrap()))
        }
    }

    fn watch(typed: &str, states: &[&'static str], until: usize) -> (Option<String>, Fake) {
        let fake = Fake {
            states: states.to_vec(),
            at: Cell::new(0),
            until,
            most_read: Cell::new(0),
            read: RefCell::new(0),
        };
        let next = || {
            fake.at.set(fake.at.get() + 1);
            true
        };
        let found = corrected(&fake, typed, next, |a, b| corrected_word(a, b, &[]));
        (found.map(|w| format!("{} {}", w.heard, w.write)), fake)
    }

    const TYPED: &str = " Ask Kartikk about it.";

    #[test]
    fn a_corrected_word_is_noticed_after_a_pause() {
        let before = "வணக்கம் 👋 Ask Kartikk about it.";
        let (found, fake) = watch(
            TYPED,
            &[
                before,
                before,
                "வணக்கம் 👋 Ask Kart about it.",
                "வணக்கம் 👋 Ask Karthi about it.",
                "வணக்கம் 👋 Ask Karthikk about it.",
            ],
            99,
        );
        assert_eq!(found.as_deref(), Some("Kartikk Karthikk"));
        assert!(fake.most_read.get() <= TYPED.len() + LONGER);
        // While they write on behind it.
        let (found, _) = watch(
            TYPED,
            &[
                "x Ask Kartikk about it.",
                "x Ask Karthikk about it. And then",
            ],
            99,
        );
        assert_eq!(found.as_deref(), Some("Kartikk Karthikk"));
    }

    #[test]
    fn a_name_corrected_just_before_sending_is_noticed_too() {
        let typed = "Hello, my name is Cassie.";
        let right = "Hello, my name is kasi.";
        // Sent: the field is empty, or something else has the cursor.
        for (states, until) in [
            (&[typed, "Hello, my name is ka.", right, ""][..], 99),
            (&[typed, right, "\n"], 99),
            (&[typed, right], 2),
        ] {
            let found = watch(typed, states, until).0;
            assert_eq!(found.as_deref(), Some("Cassie kasi"), "{states:?}");
        }
        // The only word, written anew. Any word has a capital there, and people
        // also say "cassie", so only the right name is learned.
        let (found, _) = watch("Cassie", &["Cassie", "", "k", "kasi"], 99);
        assert_eq!(found.as_deref(), Some(" kasi"));
        // As web pages give it.
        let (found, _) = watch(
            " Ask Kartikk",
            &["x\u{a0}Ask Kartikk", "x\u{a0}Ask Karthikk"],
            99,
        );
        assert_eq!(found.as_deref(), Some("Kartikk Karthikk"));
    }

    #[test]
    fn nothing_is_noticed_otherwise() {
        for states in [
            // Nothing changes, or something else.
            &["x Ask Kartikk about it."][..],
            &["x Ask Kartikk about it.", "x Ask Kartikk about it. Thanks"],
            &["x Ask Kartikk about it.", "x Ask Priya about it."],
            &["x Ask Kartikk about it.", "x"],
            &["x Ask Kartikk about it.", "y y y Ask Karthikk"],
            // Another text than ours stands there.
            &["x Ask Kartikk about them"],
        ] {
            assert_eq!(watch(TYPED, states, 99).0, None, "{states:?}");
        }
    }

    #[test]
    fn it_ends_when_the_field_is_left_or_the_time_is_over() {
        let states = ["x Ask Kartikk about it.", "x Ask Karthikk about it."];
        let (found, fake) = watch(TYPED, &states, 1);
        assert_eq!(found, None);
        assert!(*fake.read.borrow() <= 1);
        assert_eq!(*watch(TYPED, &states, 0).1.read.borrow(), 0);
        let (_, fake) = watch(TYPED, &states[..1], 999);
        assert_eq!(fake.at.get(), 120, "thirty seconds");
        // Given up from outside, such as by the next dictation.
        let stopped = corrected(&fake, TYPED, || false, |a, b| corrected_word(a, b, &[]));
        assert!(stopped.is_none());
        let long = "a ".repeat(MOST);
        assert_eq!(*watch(&long, &["x"], 99).1.read.borrow(), 0);
    }
}
