//! Text into the field of another app, as if it were typed. macOS ignores all
//! of this without the Accessibility permission.

use std::ffi::c_void;
use std::time::{Duration, Instant};

type Ref = *mut c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceCreate(state: i32) -> Ref;
    fn CGEventCreateKeyboardEvent(source: Ref, key: u16, down: bool) -> Ref;
    fn CGEventKeyboardSetUnicodeString(event: Ref, length: usize, text: *const u16);
    fn CGEventSetFlags(event: Ref, flags: u64);
    fn CGEventPost(tap: u32, event: Ref);
    fn CGEventSourceFlagsState(state: i32) -> u64;
    fn CGEventSourceCounterForEventType(state: i32, kind: u32) -> u32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: *const c_void);
}

const SESSION: i32 = 0;
const HARDWARE: i32 = 1;
const SESSION_TAP: u32 = 1;
const COMMAND: u64 = 1 << 20;
/// ⇧, ⌃, ⌥, ⌘ and fn.
const MODIFIERS: u64 = 0b1111 << 17 | 1 << 23;
/// More in one event is cut off by some apps.
const MOST: usize = 20;
const KEY_DOWN: u32 = 10;
const LEFT_CLICK: u32 = 1;
const RIGHT_CLICK: u32 = 3;
const SCROLL: u32 = 22;

struct Owned(Ref);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: from a "Create" function, released once.
            unsafe { CFRelease(self.0) };
        }
    }
}

fn post(key: u16, text: Option<&[u16]>, flags: u64) {
    // SAFETY: documented calls. A null source is allowed; a null event is
    // checked for.
    unsafe {
        let source = Owned(CGEventSourceCreate(SESSION));
        for down in [true, false] {
            let event = Owned(CGEventCreateKeyboardEvent(source.0, key, down));
            if event.0.is_null() {
                return;
            }
            if let Some(text) = text {
                CGEventKeyboardSetUnicodeString(event.0, text.len(), text.as_ptr());
            }
            CGEventSetFlags(event.0, flags);
            CGEventPost(SESSION_TAP, event.0);
        }
    }
}

/// Such as ⌘V, with the key where the letter is on this keyboard.
pub fn press_with_command(key: u16) {
    released();
    post(key, None, COMMAND);
}

/// Waits a moment for the shortcut's own keys to come up. Otherwise the text
/// would be taken for shortcuts.
fn released() {
    let end = Instant::now() + Duration::from_millis(500);
    // SAFETY: a plain question about the keyboard.
    while unsafe { CGEventSourceFlagsState(HARDWARE) } & MODIFIERS != 0 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
}

const RETURN: u16 = 36;

/// Sends a message, or ends a line where there is none to send.
pub fn press_return() {
    released();
    post(RETURN, None, 0);
}

const BACKSPACE: u16 = 51;

/// Presses ⌫ as often as `count`, for as long as `same` holds.
pub fn erase(count: usize, same: impl Fn() -> bool) {
    released();
    for i in 0..count {
        if i % 20 == 0 && !same() {
            return;
        }
        post(BACKSPACE, None, 0);
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// How often ⌫ takes this text back, where every app agrees on that. In Tamil
/// or Hindi, or with emoji, one press can remove a part of a letter.
pub fn erasable(text: &str) -> Option<usize> {
    let simple = |c: char| matches!(c, ' '..='~' | '\u{a1}'..='\u{24f}' | '\u{2010}'..='\u{2026}');
    let typed: Vec<u16> = pieces(text).concat();
    let typed = String::from_utf16(&typed).ok()?;
    typed.chars().all(simple).then(|| typed.chars().count())
}

/// Stops as soon as `same` says that something else is in front, and then
/// returns false.
pub fn type_text(text: &str, same: impl Fn() -> bool) -> bool {
    released();
    for piece in pieces(text) {
        if !same() {
            return false;
        }
        post(0, Some(&piece), 0);
        // Some apps lose events that come all at once.
        std::thread::sleep(Duration::from_millis(2));
    }
    true
}

/// No line breaks: in a chat they would send the message.
fn pieces(text: &str) -> Vec<Vec<u16>> {
    let mut pieces: Vec<Vec<u16>> = vec![];
    for c in text.chars() {
        let c = if matches!(c, '\n' | '\r' | '\t') {
            ' '
        } else {
            c
        };
        if c.is_control() {
            continue;
        }
        let mut units = [0; 2];
        let units = c.encode_utf16(&mut units);
        match pieces.last_mut() {
            Some(last) if last.len() + units.len() <= MOST => last.extend_from_slice(units),
            _ => pieces.push(units.to_vec()),
        }
    }
    pieces
}

/// Counts of keys, clicks and scrolls since the Mac started. They say that
/// something was pressed, never what.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Presses([u32; 4]);

/// How a dictation was begun.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Start {
    /// With a combination of keys.
    Key,
    /// With the floating button.
    Click,
    /// With a lone ⌥ or a button at the side of the mouse, which are not among
    /// the counted ones.
    #[default]
    Silent,
}

impl Presses {
    pub fn now() -> Self {
        // SAFETY: plain questions about counts.
        Self(
            [KEY_DOWN, LEFT_CLICK, RIGHT_CLICK, SCROLL]
                .map(|kind| unsafe { CGEventSourceCounterForEventType(SESSION, kind) }),
        )
    }

    #[cfg(test)]
    pub fn test(keys: u32) -> Self {
        Self([keys, 0, 0, 0])
    }

    /// Our own keys are counted too, a moment later. Waits until they are.
    pub fn settled() -> Self {
        let end = Instant::now() + Duration::from_millis(600);
        let mut last = Self::now();
        loop {
            std::thread::sleep(Duration::from_millis(60));
            let now = Self::now();
            if now == last || Instant::now() >= end {
                return now;
            }
            last = now;
        }
    }

    /// As it would be if nobody had scrolled since `before`.
    pub fn without_scrolls(mut self, before: &Self) -> Self {
        self.0[3] = before.0[3];
        self
    }

    /// Nothing but the press that begins the next dictation, which is counted
    /// before we hear of it. Scrolling moves no cursor.
    pub fn only_start_since(&self, before: &Self, start: Start) -> bool {
        let more = |i: usize| self.0[i].wrapping_sub(before.0[i]);
        let (keys, clicks) = match start {
            Start::Key => (1, 0),
            Start::Click => (0, 1),
            Start::Silent => (0, 0),
        };
        more(0) <= keys && more(1) <= clicks && more(2) == 0
    }

    /// Nothing but the two clicks that choose Undo in the menu. Another click
    /// may have put the cursor elsewhere.
    pub fn only_menu_since(&self, before: &Self) -> bool {
        let more = |i: usize| self.0[i].wrapping_sub(before.0[i]);
        more(0) == 0 && more(1) <= 1 && more(2) <= 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_between_characters_and_nothing_is_lost() {
        let text = "வணக்கம், நாளை பார்க்கலாம் 👩‍👩‍👧 done. ".repeat(20);
        let cut = pieces(&text);
        assert!(cut.iter().all(|p| p.len() <= MOST));
        let whole: String = cut.iter().map(|p| String::from_utf16(p).unwrap()).collect();
        assert_eq!(whole, text);
    }

    #[test]
    fn only_simple_text_is_taken_back_letter_by_letter() {
        assert_eq!(erasable("Café, at ten.\n"), Some(14));
        assert_eq!(erasable("வணக்கம்"), None);
        assert_eq!(erasable("ok 👍"), None);
    }

    #[test]
    fn undo_is_off_once_something_else_was_pressed() {
        let before = Presses([5, 5, 5, 5]);
        assert!(Presses([5, 6, 6, 9]).only_menu_since(&before));
        assert!(!Presses([6, 5, 5, 5]).only_menu_since(&before), "a key");
        assert!(!Presses([5, 7, 6, 5]).only_menu_since(&before), "a click");
    }

    #[test]
    fn the_press_that_starts_a_dictation_is_not_somebody_typing() {
        let before = Presses([5, 5, 5, 5]);
        let since = |now, start| Presses(now).only_start_since(&before, start);
        assert!(since([6, 5, 5, 5], Start::Key));
        assert!(since([5, 6, 5, 9], Start::Click));
        for start in [Start::Key, Start::Click, Start::Silent] {
            assert!(since([5, 5, 5, 5], start));
            assert!(!since([7, 5, 5, 5], start), "another key");
            assert!(!since([5, 7, 5, 5], start), "another click");
            assert!(!since([5, 5, 6, 5], start), "a menu");
            assert!(!since([6, 6, 5, 5], start), "both");
        }
        assert!(!since([6, 5, 5, 5], Start::Click));
        assert!(!since([5, 6, 5, 5], Start::Key));
        assert!(!since([6, 5, 5, 5], Start::Silent));
        // Counts begin again after the largest.
        let before = Presses([u32::MAX, 0, 0, 0]);
        assert!(Presses([0, 0, 0, 0]).only_start_since(&before, Start::Key));
    }

    #[test]
    fn line_breaks_are_never_typed() {
        let typed: Vec<u16> = pieces("a\nb\tc\u{1b}\r").concat();
        assert_eq!(String::from_utf16(&typed).unwrap(), "a b c ");
    }
}
