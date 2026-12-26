//! The text around the cursor in the field of another app, and where its
//! words are on the screen.
//!
//! Read only while "Check spelling and grammar as I type" is on, never from a
//! password field and never while macOS keeps typing secret. At most
//! [`BEFORE`] + [`AFTER`] units are read at a time. The text is given to
//! macOS's checker and forgotten; nothing of it is stored or logged.

use super::found::Found;
use crate::float::access::{self, Element, Field, Range};
use crate::float::place::Rect;
use zeroize::Zeroizing;

/// UTF-16 units read before and after the cursor.
pub const BEFORE: usize = 1500;
pub const AFTER: usize = 500;
/// Where an app only gives the whole text, a longer one is left alone.
const MOST_WHOLE: usize = 4000;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> bool;
}

/// macOS hides what is typed from other apps: a password is being entered
/// somewhere, or a terminal asked for it.
pub fn is_secret() -> bool {
    // SAFETY: no arguments.
    unsafe { IsSecureEventInputEnabled() }
}

/// A text field with the cursor, and a part of its text.
pub struct Read {
    field: Element,
    pid: i32,
    pub text: Zeroizing<String>,
    /// Where `text` begins in the field, in UTF-16 units.
    offset: usize,
    /// Whether the field has more text before and after it.
    pub cut: (bool, bool),
    cursor: usize,
}

/// The part of a text of `length` units to read around `cursor`.
pub fn window(cursor: usize, length: usize) -> (usize, usize) {
    let cursor = cursor.min(length);
    let from = cursor.saturating_sub(BEFORE);
    let to = (cursor + AFTER).min(length);
    (from, to)
}

/// None unless the app in front has the cursor in a text field that may be
/// read, and says what is in it.
pub fn read(pid: i32) -> Option<Read> {
    if is_secret() {
        return None;
    }
    let field = access::focused(pid).filter(|f| access::role(f) == Field::Text)?;
    let selected = field.range("AXSelectedTextRange")?;
    let cursor = usize::try_from(selected.from + selected.length).ok()?;
    let length = field.number("AXNumberOfCharacters");
    let part = length.and_then(|length| {
        let (from, to) = window(cursor, length);
        let range = Range {
            from: isize::try_from(from).ok()?,
            length: isize::try_from(to - from).ok()?,
        };
        let text = Zeroizing::new(field.text_in(range)?);
        // Some apps answer with something else than was asked for.
        let fits = text.encode_utf16().count() == to - from;
        fits.then_some((text, from, (from > 0, to < length)))
    });
    let whole = || {
        if length.is_some_and(|length| length > MOST_WHOLE) {
            return None;
        }
        let text = Zeroizing::new(field.text("AXValue")?);
        let short = text.encode_utf16().count() <= MOST_WHOLE;
        short.then_some((text, 0, (false, false)))
    };
    let (text, offset, cut) = part.or_else(whole)?;
    Some(Read {
        field,
        pid,
        text,
        offset,
        cut,
        cursor,
    })
}

impl Read {
    fn range(&self, found: &Found) -> Option<Range> {
        Some(Range {
            from: isize::try_from(self.offset + found.from).ok()?,
            length: isize::try_from(found.length).ok()?,
        })
    }

    /// Where the field is on the screen, from its upper left corner.
    pub fn frame(&self) -> Option<Rect> {
        self.field.frame()
    }

    /// Where this mistake is on the screen, if the app says.
    pub fn place(&self, found: &Found) -> Option<Rect> {
        self.field.bounds_of(self.range(found)?)
    }

    /// Whether the same field still has the cursor.
    pub fn is_there(&self) -> bool {
        let same = |f: &Element| f.is(&self.field) && access::role(f) == Field::Text;
        !is_secret() && access::focused(self.pid).is_some_and(|f| same(&f))
    }

    pub fn pid(&self) -> i32 {
        self.pid
    }

    /// Selects the mistake, if it still stands there, so that it can be
    /// replaced. False when the app does not do it or the text has changed.
    fn select(&self, found: &Found) -> bool {
        let Some(range) = self.range(found) else {
            return false;
        };
        let still = self.field.text_in(range).map(Zeroizing::new);
        if still.as_deref().map(String::as_str) != Some(&*found.word) {
            return false;
        }
        let selected =
            self.field.select(range) && self.field.range("AXSelectedTextRange") == Some(range);
        let text = self.field.text("AXSelectedText").map(Zeroizing::new);
        selected && text.as_deref().map(String::as_str) == Some(&*found.word)
    }

    /// Writes `new` in place of the mistake and puts the cursor back where it
    /// was. `type_it` types into the app in front, for apps that select but do
    /// not replace. False when nothing was changed.
    pub fn replace(&self, found: &Found, new: &str, type_it: impl FnOnce(&str) -> bool) -> bool {
        if !self.is_there() || !self.select(found) {
            return false;
        }
        let Some(range) = self.range(found) else {
            return false;
        };
        let written = Range {
            length: isize::try_from(new.encode_utf16().count()).unwrap_or(0),
            ..range
        };
        let stands = || {
            let now = self.field.text_in(written).map(Zeroizing::new);
            now.as_deref().map(String::as_str) == Some(new)
        };
        let done = (self.field.replace_selected(new) && stands()) || type_it(new);
        if done {
            let grown = written.length - range.length;
            let cursor = isize::try_from(self.cursor).unwrap_or(0);
            let after = cursor >= range.from + range.length;
            let back = Range {
                from: if after { cursor + grown } else { cursor },
                length: 0,
            };
            self.field.select(back);
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_part_around_the_cursor_is_read() {
        assert_eq!(window(10, 40), (0, 40));
        assert_eq!(window(5000, 9000), (3500, 5500));
        assert_eq!(window(9000, 9000), (7500, 9000));
        // An app that puts the cursor behind its own text.
        assert_eq!(window(50, 40), (0, 40));
        let (from, to) = window(usize::MAX / 2, usize::MAX);
        assert_eq!(to - from, BEFORE + AFTER);
    }

    /// With a real app, by hand: `MEETING_DESK_CHECK_PID=<pid> cargo test -p
    /// meeting-desk -- --ignored a_real_field --nocapture`. Needs the
    /// Accessibility permission for whoever runs the test. Prints counts and
    /// places, never the text.
    #[test]
    #[ignore = "reads the text field of a running app"]
    fn a_real_field_says_where_its_mistakes_are() {
        use crate::float::check::found::{worth_showing, Known};
        use crate::float::check::plan::plan;
        use crate::float::check::spell;
        let pid = std::env::var("MEETING_DESK_CHECK_PID").expect("a process id");
        let read = read(pid.parse().unwrap()).expect("a text field with the cursor");
        let found = spell::mistakes(&read.text, true);
        let found = worth_showing(&read.text, found, &Known::default());
        let places: Vec<_> = found.iter().map(|one| read.place(one)).collect();
        let shown = plan(read.frame(), &places);
        println!(
            "{} units, {} mistakes, field {:?}",
            read.text.encode_utf16().count(),
            found.len(),
            read.frame()
        );
        println!("places {places:?}");
        println!("shown {shown:?}");
        if let Ok(word) = std::env::var("MEETING_DESK_CHECK_FIX") {
            let one = found
                .iter()
                .find(|one| one.word == word)
                .expect("that mistake");
            let new = one.suggestions.first().expect("a suggestion");
            assert!(read.replace(one, new, |_| false), "not replaced");
        }
    }
}
