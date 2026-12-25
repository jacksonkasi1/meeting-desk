//! Notices that a person corrects one word right after it was typed for them.
//! It looks only at the words we typed ourselves, for a short time, and keeps
//! nothing but the one pair of words, which is then offered.

use md_types::CorrectionLook;
use std::time::Duration;
use zeroize::Zeroizing;

/// How long it looks, and how often.
const LONGEST: Duration = Duration::from_secs(120);
pub const EVERY: Duration = Duration::from_millis(250);
/// Looks without a change after which the correction is finished: two seconds, as an
/// unfinished word must not be saved.
const CALM: usize = 8;
/// A corrected word can be this much longer. In UTF-16 units.
const LONGER: usize = 40;
/// A longer text is not looked at.
const MOST: usize = 4000;
/// Looks in a row without an answer after which the field counts as left. Busy
/// apps miss one now and then.
const MISSED: usize = 8;
/// Signs of the field itself between our text and the cursor.
const BEHIND: usize = 2;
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
/// before and after, and `tell` each word that was corrected.
pub fn corrected<W>(
    field: &dyn Reader,
    typed: &str,
    mut next: impl FnMut() -> bool,
    rule: impl Fn(&str, &str) -> Option<W>,
    mut tell: impl FnMut(W),
) -> CorrectionLook {
    let count = |text: &str| text.split_whitespace().count();
    let length = typed.encode_utf16().count();
    if length > MOST || count(typed) == 0 {
        return CorrectionLook::NotHere;
    }
    let found = (0..TRIES).find_map(|n| {
        if n > 0 && !next() {
            return None;
        }
        place(field, typed)
    });
    let Some(place) = found else {
        return CorrectionLook::Unreadable;
    };
    let mut look = CorrectionLook::Unchanged;
    // What they correct from, which is their own text after the first time.
    let mut base = Zeroizing::new(typed.trim().to_owned());
    let mut last = base.clone();
    // As they corrected it so far. Many send a message right after that.
    let mut found = None;
    let (mut calm, mut missed) = (0, 0);
    let looks = LONGEST.as_millis() / EVERY.as_millis();
    for _ in 0..looks {
        if !next() {
            break;
        }
        let there = field.is_there().then(|| ours(field, &place)).flatten();
        let Some(text) = there else {
            missed += 1;
            if missed > MISSED {
                break;
            }
            continue;
        };
        missed = 0;
        let words = count(&base);
        // They may go on writing behind it.
        let text = Zeroizing::new(first_words(&text, words).trim().to_owned());
        if text.is_empty() && words > 1 {
            // It was sent. What comes next is another text.
            break;
        }
        calm = if text == last { calm + 1 } else { 0 };
        // Empty while they write the only word anew.
        if calm == 0 && !text.is_empty() {
            found = rule(&base, &text);
            if look != CorrectionLook::Offered {
                look = CorrectionLook::NoWord;
            }
        }
        last = text;
        if calm >= CALM && !last.is_empty() {
            if let Some(word) = found.take() {
                look = CorrectionLook::Offered;
                tell(word);
                base = last.clone();
            }
        }
    }
    if let Some(word) = found {
        look = CorrectionLook::Offered;
        tell(word);
    }
    look
}

/// Where our text stands, and how long everything was.
struct Place {
    from: usize,
    length: usize,
    whole: usize,
}

/// What stands now where we typed.
fn ours(field: &dyn Reader, place: &Place) -> Option<Zeroizing<String>> {
    // What was added, wherever that is, moves the end.
    let now = field.length()?;
    let end = (place.length + now).saturating_sub(place.whole);
    let end = end
        .min(place.length + LONGER)
        .min(now.saturating_sub(place.from));
    match end {
        0 => Some(Zeroizing::default()),
        _ => field.text(place.from, end),
    }
}

/// None unless exactly our text ends at the cursor, or right before it: some
/// fields end with a line of their own, and some drop the space we began with.
fn place(field: &dyn Reader, typed: &str) -> Option<Place> {
    if !field.is_there() {
        return None;
    }
    let (cursor, whole) = (field.cursor()?, field.length()?);
    let is_ours = |typed: &str, behind: usize| {
        let length = typed.encode_utf16().count();
        let from = cursor.checked_sub(length + behind)?;
        let there = field.text(from, length)?;
        let same = there.chars().map(plain).eq(typed.chars().map(plain));
        same.then_some(Place {
            from,
            length,
            whole,
        })
    };
    let bare = typed.trim();
    is_ours(typed, 0).or_else(|| (0..=BEHIND).find_map(|n| is_ours(bare, n)))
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
    use md_engine::{changed_word, corrected_word, Change};
    use md_types::DictionaryWord;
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
        let mut all = vec![];
        let rule = |a: &str, b: &str| corrected_word(a, b, &[]);
        let tell = |w: DictionaryWord| all.push(format!("{} {}", w.heard, w.write));
        let look = corrected(&fake, typed, next, rule, tell);
        assert_eq!(look == CorrectionLook::Offered, !all.is_empty());
        (all.pop(), fake)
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
    fn each_corrected_word_is_noticed_and_nothing_after_sending() {
        let fake = |states: Vec<&'static str>| Fake {
            states,
            at: Cell::new(0),
            until: 999,
            most_read: Cell::new(0),
            read: RefCell::new(0),
        };
        let all = |fake: &Fake, typed: &str| {
            let mut all = vec![];
            let next = || {
                fake.at.set(fake.at.get() + 1);
                true
            };
            let rule = |a: &str, b: &str| changed_word(a, b, &[]);
            let tell = |c: Change| all.push((c.word.write, c.is_sure));
            let look = corrected(fake, typed, next, rule, tell);
            (all, look)
        };
        let one = "Ask Karthikk on Monday";
        let two = "Ask Karthikk on Tuesday";
        let mut states = vec!["Ask Kartikk on Monday"];
        states.extend([one; 10]);
        states.extend([two; 10]);
        // Sent, and a new text that has one other word.
        states.extend(["", "Ask Karthikk on Friday"]);
        let (words, look) = all(&fake(states), "Ask Kartikk on Monday");
        assert_eq!(
            words,
            [("Karthikk".into(), true), ("Tuesday".into(), false)]
        );
        assert_eq!(look, CorrectionLook::Offered);
        // The field has a last line of its own, and dropped our space.
        let states = vec!["Ask Kartikk\n", "Ask Karthikk\n"];
        assert_eq!(all(&fake(states), " Ask Kartikk").0.len(), 1);
        let (words, look) = all(&fake(vec!["something else"]), "Ask Kartikk");
        assert!(words.is_empty() && look == CorrectionLook::Unreadable);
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
        assert_eq!(fake.at.get(), 480, "two minutes");
        // Given up from outside, such as by the next dictation.
        let rule = |a: &str, b: &str| corrected_word(a, b, &[]);
        let stopped = corrected(&fake, TYPED, || false, rule, |_| panic!());
        assert_ne!(stopped, CorrectionLook::Offered);
        let long = "a ".repeat(MOST);
        assert_eq!(*watch(&long, &["x"], 99).1.read.borrow(), 0);
    }
}
