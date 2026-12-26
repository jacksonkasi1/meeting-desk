//! Notices that a person corrects words right after they were typed for them.
//! It looks only at the words we typed ourselves, for a short time, and keeps
//! nothing but the pairs of words, which are then offered.

use md_types::CorrectionLook;
use std::time::Duration;
use zeroize::Zeroizing;

/// How long it looks, and how often.
const LONGEST: Duration = Duration::from_secs(120);
pub const EVERY: Duration = Duration::from_millis(250);
/// Without a change for this long a correction is finished. By the clock, as a
/// busy app takes its time over every look.
const CALM: Duration = Duration::from_millis(1500);
/// A corrected text can be this much longer. In UTF-16 units.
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
/// What stands right before our text, to know that it has not moved.
const BEFORE: usize = 8;
/// Too short to be found again by itself.
const SHORTEST: usize = 3;

/// A text field of another app. Places are counted in UTF-16 units.
pub trait Reader {
    /// It still has the cursor, and is no password field. To be asked before
    /// anything is read.
    fn is_there(&self) -> bool;
    fn cursor(&self) -> Option<usize>;
    fn length(&self) -> Option<usize>;
    fn text(&self, from: usize, length: usize) -> Option<Zeroizing<String>>;
    /// Everything, where it is not too long. Only asked for when the cursor
    /// does not say where our text is.
    fn all(&self) -> Option<Zeroizing<String>>;
}

/// `next` waits for [`EVERY`] and says how long it has been looking, or None
/// to end it. `rule` gets the words as they were typed and as they stand now,
/// and `tell` each changed word once.
pub fn corrected<W: Clone + PartialEq>(
    field: &dyn Reader,
    typed: &str,
    mut next: impl FnMut() -> Option<Duration>,
    rule: impl Fn(&str, &str) -> Vec<W>,
    mut tell: impl FnMut(W),
) -> CorrectionLook {
    let count = |text: &str| text.split_whitespace().count();
    let length = typed.encode_utf16().count();
    if length > MOST || count(typed) == 0 {
        return CorrectionLook::NotHere;
    }
    let found = (0..TRIES).find_map(|n| {
        if n > 0 && next().is_none() {
            return None;
        }
        place(field, typed)
    });
    let Some(place) = found else {
        return CorrectionLook::Unreadable;
    };
    // Always compared with what we typed: a word they are still writing is
    // then offered as it ends up, not letter by letter.
    let typed = Zeroizing::new(typed.trim().to_owned());
    let words = count(&typed);
    let mut look = CorrectionLook::Unchanged;
    let mut told: Vec<W> = vec![];
    let mut judge = |text: &str, look: &mut CorrectionLook| {
        let new: Vec<W> = rule(&typed, text)
            .into_iter()
            .filter(|change| !told.contains(change))
            .collect();
        if !new.is_empty() {
            *look = CorrectionLook::Offered;
        } else if *look != CorrectionLook::Offered {
            *look = CorrectionLook::NoWord;
        }
        for change in new {
            told.push(change.clone());
            tell(change);
        }
    };
    let mut last = typed.clone();
    // Since when it stands as it does, if nobody has looked at that yet.
    let mut changed = None;
    let mut missed = 0;
    while let Some(now) = next().filter(|now| *now < LONGEST) {
        let there = field.is_there().then(|| ours(field, &place)).flatten();
        let Some(text) = there else {
            missed += 1;
            if missed > MISSED {
                break;
            }
            continue;
        };
        missed = 0;
        // With what they go on writing behind it, which is no correction.
        let text = Zeroizing::new(text.trim().to_owned());
        if text.is_empty() && words > 1 {
            // It was sent. What comes next is another text.
            break;
        }
        if text != last {
            last = text;
            changed = Some(now);
            continue;
        }
        // Empty while they write the only word anew.
        let calm = changed.is_some_and(|since| now.saturating_sub(since) >= CALM);
        if calm && !last.is_empty() {
            changed = None;
            judge(&last, &mut look);
        }
    }
    // Many send a message, or leave, right after correcting it.
    if changed.is_some() && !last.is_empty() {
        judge(&last, &mut look);
    }
    look
}

/// Where our text stands, and how long everything was.
struct Place {
    from: usize,
    length: usize,
    whole: usize,
    /// What stood right before it. While that is there, ours has not moved.
    before: Zeroizing<String>,
}

/// What stands now where we typed. None if it cannot be read, or if something
/// was written or deleted before it: then it is no longer known where it is.
fn ours(field: &dyn Reader, place: &Place) -> Option<Zeroizing<String>> {
    // What was added, wherever that is, moves the end.
    let now = field.length()?;
    let grown = (place.length + now).saturating_sub(place.whole);
    let end = grown
        .min(place.length + LONGER)
        .min(now.saturating_sub(place.from));
    let before = place.before.encode_utf16().count();
    let read = field.text(place.from - before, before + end)?;
    let letters = place.before.chars().count();
    let cut = read.char_indices().nth(letters).map_or(read.len(), |c| c.0);
    let (head, text) = read.split_at(cut);
    if !head.chars().map(plain).eq(place.before.chars().map(plain)) {
        return None;
    }
    // More was added than is read, so the last word may be cut in two.
    let text = match text.rfind(char::is_whitespace) {
        Some(at) if grown > end => &text[..at],
        _ => text,
    };
    Some(Zeroizing::new(text.to_owned()))
}

/// None unless exactly our text stands there: where it ends at the cursor, or
/// right before it, as some fields end with a line of their own and some drop
/// the space we began with. Editors in web pages often do not say where the
/// cursor is, or say it late; there the last place where our text stands is
/// taken.
fn place(field: &dyn Reader, typed: &str) -> Option<Place> {
    if !field.is_there() {
        return None;
    }
    let whole = field.length()?;
    let is_ours = |typed: &str, cursor: usize, behind: usize| {
        let length = typed.encode_utf16().count();
        let from = cursor.checked_sub(length + behind)?;
        let there = field.text(from, length)?;
        let same = there.chars().map(plain).eq(typed.chars().map(plain));
        same.then_some((from, length))
    };
    let bare = typed.trim();
    let at_cursor = field.cursor().and_then(|cursor| {
        is_ours(typed, cursor, 0).or_else(|| (0..=BEHIND).find_map(|n| is_ours(bare, cursor, n)))
    });
    let (from, length) = at_cursor.or_else(|| anywhere(field, bare))?;
    // Fewer where a letter of two units would be cut in two.
    let mut before = (0..=BEFORE.min(from)).rev();
    let before = before.find_map(|n| field.text(from - n, n).filter(|_| n > 0));
    Some(Place {
        from,
        length,
        whole,
        before: before.unwrap_or_default(),
    })
}

/// The last place where our text stands in everything the field holds.
fn anywhere(field: &dyn Reader, bare: &str) -> Option<(usize, usize)> {
    if bare.chars().count() < SHORTEST {
        return None;
    }
    let all = field.all()?;
    let all: Zeroizing<String> = Zeroizing::new(all.chars().map(plain).collect());
    let wanted: Zeroizing<String> = Zeroizing::new(bare.chars().map(plain).collect());
    let at = all.rfind(wanted.as_str())?;
    let from = all[..at].encode_utf16().count();
    Some((from, bare.encode_utf16().count()))
}

/// Pages keep some spaces as others, and macOS bends quotes. Every sign stays
/// as long as it was, so that places stay the same.
fn plain(c: char) -> char {
    match c {
        '\u{a0}' | '\n' => ' ',
        '‘' | '’' => '\'',
        '“' | '”' => '"',
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use md_engine::{changed_words, Change};
    use std::cell::{Cell, RefCell};

    /// A field in which something else stands at each look.
    struct Fake {
        states: Vec<&'static str>,
        at: Cell<usize>,
        /// Gone, or a password field, from this look on.
        until: usize,
        /// As an editor in a web page that does not say where the cursor is.
        no_cursor: bool,
        most_read: Cell<usize>,
        read: RefCell<usize>,
    }

    impl Fake {
        fn new(states: &[&'static str]) -> Self {
            Self {
                states: states.to_vec(),
                at: Cell::new(0),
                until: 999,
                no_cursor: false,
                most_read: Cell::new(0),
                read: RefCell::new(0),
            }
        }

        fn now(&self) -> Vec<u16> {
            let at = self.at.get().min(self.states.len() - 1);
            self.states[at].encode_utf16().collect()
        }

        /// A quarter of a second passes with each look.
        fn next(&self) -> Option<Duration> {
            self.at.set(self.at.get() + 1);
            Some(EVERY * self.at.get() as u32)
        }
    }

    impl Reader for Fake {
        fn is_there(&self) -> bool {
            self.at.get() < self.until
        }
        fn cursor(&self) -> Option<usize> {
            (!self.no_cursor).then(|| self.now().len())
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
            String::from_utf16(part).ok().map(Zeroizing::new)
        }
        fn all(&self) -> Option<Zeroizing<String>> {
            assert!(self.is_there(), "it reads what it must not");
            String::from_utf16(&self.now()).ok().map(Zeroizing::new)
        }
    }

    fn names(fake: &Fake, typed: &str) -> Option<String> {
        let mut all = vec![];
        let rule = |a: &str, b: &str| changed_words(a, b, &[]);
        // Only what is saved without asking.
        let tell = |c: Change| {
            if c.is_sure {
                all.push(format!("{} {}", c.word.heard, c.word.write));
            }
        };
        let look = corrected(fake, typed, || fake.next(), rule, tell);
        assert!(look == CorrectionLook::Offered || all.is_empty());
        all.pop()
    }

    fn watch(typed: &str, states: &[&'static str], until: usize) -> (Option<String>, Fake) {
        let fake = Fake {
            until,
            ..Fake::new(states)
        };
        (names(&fake, typed), fake)
    }

    /// Every changed word, as "heard>written", with a "?" if it is asked about.
    fn changes(fake: &Fake, typed: &str) -> (Vec<String>, CorrectionLook) {
        let mut all = vec![];
        let rule = |a: &str, b: &str| changed_words(a, b, &[]);
        let tell = |c: Change| {
            let asks = if c.is_sure { "" } else { "?" };
            all.push(format!("{}>{}{asks}", c.was, c.word.write));
        };
        let look = corrected(fake, typed, || fake.next(), rule, tell);
        (all, look)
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
        assert!(fake.most_read.get() <= TYPED.len() + LONGER + BEFORE);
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
    fn it_does_not_wait_for_return_nor_for_a_slow_app() {
        let right = "Ask Karthikk about it.";
        let mut states = vec!["Ask Kartikk about it.", "Ask Karth about it."];
        states.extend([right; 8]);
        let fake = Fake::new(&states);
        let mut told_at = None;
        let rule = |a: &str, b: &str| changed_words(a, b, &[]);
        let look = corrected(
            &fake,
            "Ask Kartikk about it.",
            || fake.next(),
            rule,
            |_| told_at = told_at.or(Some(fake.at.get())),
        );
        assert_eq!(look, CorrectionLook::Offered);
        // Written at the second look, so known a second and a half later.
        assert_eq!(told_at, Some(8));

        // An app that answers once a second is given no more time than that.
        let slow = Fake::new(&["Ask Kartikk about it.", right, right, right, right]);
        let mut told_at = None;
        let clock = || {
            slow.at.set(slow.at.get() + 1);
            Some(Duration::from_secs(slow.at.get() as u64))
        };
        let rule = |a: &str, b: &str| changed_words(a, b, &[]);
        corrected(&slow, "Ask Kartikk about it.", clock, rule, |_| {
            told_at = told_at.or(Some(slow.at.get()));
        });
        assert_eq!(told_at, Some(3), "by the clock, not by the looks");
    }

    #[test]
    fn a_word_still_being_written_is_offered_as_it_ends_up() {
        // A pause in the middle of the name, then the rest.
        let mut states = vec!["Ask Kartikk now", "Ask Karthi now"];
        states.extend(["Ask Karthi now"; 8]);
        states.extend(["Ask Karthik now"; 8]);
        let (all, _) = changes(&Fake::new(&states), "Ask Kartikk now");
        // Both from the word we typed, so the second can take the place of
        // the first; never "Karthi" for "Karthik".
        assert_eq!(all, ["Kartikk>Karthi", "Kartikk>Karthik"]);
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
    fn every_corrected_word_is_noticed_and_nothing_after_sending() {
        // Three places changed before the first pause, one of them into two
        // words.
        let typed = "Ask Kartikk on Monday about the lake house";
        let mut states = vec![typed];
        states.extend(["Ask Karthikk on Tuesday morning about the lake home"; 10]);
        // Sent, and a new text that has one other word.
        states.extend(["", "Ask Karthikk on Friday about the lake home"]);
        let (words, look) = changes(&Fake::new(&states), typed);
        assert_eq!(
            words,
            ["Kartikk>Karthikk", "Monday>Tuesday morning?", "house>home?"]
        );
        assert_eq!(look, CorrectionLook::Offered);

        // One after the other, each once.
        let one = "Ask Karthikk on Monday";
        let two = "Ask Karthikk on Tuesday";
        let mut states = vec!["Ask Kartikk on Monday"];
        states.extend([one; 10]);
        states.extend([two; 10]);
        let (words, _) = changes(&Fake::new(&states), "Ask Kartikk on Monday");
        assert_eq!(words, ["Kartikk>Karthikk", "Monday>Tuesday?"]);

        // The field has a last line of its own, and dropped our space.
        let states = ["Ask Kartikk\n", "Ask Karthikk\n"];
        assert_eq!(changes(&Fake::new(&states), " Ask Kartikk").0.len(), 1);
        let (words, look) = changes(&Fake::new(&["something else"]), "Ask Kartikk");
        assert!(words.is_empty() && look == CorrectionLook::Unreadable);
    }

    #[test]
    fn our_text_is_found_where_the_cursor_is_not_told() {
        let web = |states: &[&'static str]| Fake {
            no_cursor: true,
            ..Fake::new(states)
        };
        let states = ["Hi Ask Kartikk\n\n", "Hi Ask Karthikk\n\n"];
        let (words, _) = changes(&web(&states), " Ask Kartikk");
        assert_eq!(words, ["Kartikk>Karthikk"]);
        // The cursor has moved into the word by the first look.
        let fake = Fake::new(&["Hi Ask Kartikk and more", "Hi Ask Karthikk and more"]);
        assert_eq!(changes(&fake, " Ask Kartikk").0, ["Kartikk>Karthikk"]);
        // Said twice: the last is ours.
        let states = ["okay then. okay then", "okay then. okay than"];
        assert_eq!(changes(&web(&states), "okay then").0, ["then>than?"]);
        // Too short to know it again, or not there.
        for (typed, state) in [("ok", "ok ok"), ("Ask Kartikk", "Ask Priya")] {
            let (_, look) = changes(&web(&[state]), typed);
            assert_eq!(look, CorrectionLook::Unreadable);
        }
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
    fn what_moves_our_text_is_no_correction() {
        let typed = "Hello team, the report is ready";
        for states in [
            // Deleted or written before it: our words are somewhere else now.
            &[
                "Well. Hello team, the report is ready",
                "W Hello team, the report is ready",
            ][..],
            &[
                "Well. Hello team, the report is ready",
                "Hello team, the report is ready",
            ],
            &[
                "Well. Hello team, the report is ready",
                "Well then. So, Hello team, the report is ready",
            ],
            // Everything written anew.
            &[
                "Hello team, the report is ready",
                "Nobody has seen that thing so far",
            ],
            // A long piece put into the middle, which cuts the end off.
            &[
                "Hello team, the report is ready",
                "Hello team, and everybody else who may read this later, the report is ready",
            ],
        ] {
            let (words, _) = changes(&Fake::new(states), typed);
            assert!(words.is_empty(), "{states:?}: {words:?}");
        }
    }

    #[test]
    fn it_ends_when_the_field_is_left_or_the_time_is_over() {
        let states = ["x Ask Kartikk about it.", "x Ask Karthikk about it."];
        let (found, fake) = watch(TYPED, &states, 1);
        assert_eq!(found, None);
        assert!(*fake.read.borrow() <= 2);
        assert_eq!(*watch(TYPED, &states, 0).1.read.borrow(), 0);
        let (_, fake) = watch(TYPED, &states[..1], 999);
        assert_eq!(fake.at.get(), 480, "two minutes");
        // Given up from outside, such as by the next dictation.
        let rule = |a: &str, b: &str| changed_words(a, b, &[]);
        let stopped = corrected(&fake, TYPED, || None, rule, |_| panic!());
        assert_ne!(stopped, CorrectionLook::Offered);
        let long = "a ".repeat(MOST);
        assert_eq!(*watch(&long, &["x"], 99).1.read.borrow(), 0);
    }
}
