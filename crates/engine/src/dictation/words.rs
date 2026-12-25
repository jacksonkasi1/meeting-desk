//! The text of one dictation, and what is told while it grows.

use crate::live::page::Lines;
use crate::{Event, Events};
use md_types::{AppError, LiveLine};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, PartialEq)]
pub enum DictationEvent {
    /// The microphone delivers sound. Only from now on is anybody heard.
    Hearing,
    ModelReady,
    /// Everything so far. `partial` may still change.
    Words {
        settled: Zeroizing<String>,
        partial: Zeroizing<String>,
    },
    /// Finishing has all of the words, and only improves them now.
    AllHeard,
    /// How loud it is, from 0 to 1, twenty times a second.
    Level(f32),
    /// It ended by itself, and `finish_dictation` has the words. With an error
    /// some may be missing.
    Ended(Option<AppError>),
}

/// Never shows what was dictated.
impl fmt::Debug for DictationEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Hearing => f.write_str("Hearing"),
            Self::ModelReady => f.write_str("ModelReady"),
            Self::Words { settled, partial } => {
                write!(f, "Words({} + {} bytes)", settled.len(), partial.len())
            }
            Self::Level(level) => write!(f, "Level({level:.2})"),
            Self::AllHeard => f.write_str("AllHeard"),
            Self::Ended(None) => f.write_str("Ended"),
            Self::Ended(Some(e)) => write!(f, "Ended({:?})", e.code),
        }
    }
}

pub(super) struct Words {
    text: Mutex<Text>,
    /// Whether words are sent while a person speaks.
    shown: bool,
    events: Events,
    /// Held while something is sent, so that nothing follows a [`Self::hush`].
    sending: Mutex<()>,
    hushed: AtomicBool,
}

#[derive(Default)]
struct Text {
    settled: Zeroizing<String>,
    /// The last line, which may still change.
    open: Zeroizing<String>,
}

impl Words {
    pub fn new(events: Events, shown: bool) -> Self {
        Self {
            text: Mutex::default(),
            shown,
            events,
            sending: Mutex::default(),
            hushed: AtomicBool::new(false),
        }
    }

    pub fn are_shown(&self) -> bool {
        self.shown
    }

    pub fn send(&self, event: DictationEvent) {
        let _sending = lock(&self.sending);
        if !self.hushed.load(Ordering::Acquire) {
            (self.events)(Event::Dictation(event));
        }
    }

    /// Nothing is sent from now on. Waits for what is being sent, but not for
    /// long: the receiver may be the one who calls.
    pub fn hush(&self) {
        self.hushed.store(true, Ordering::Release);
        for _ in 0..50 {
            if self.sending.try_lock().is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    pub fn all(&self) -> Zeroizing<String> {
        let text = lock(&self.text);
        joined(&text.settled, &text.open)
    }

    pub fn forget(&self) {
        *lock(&self.text) = Text::default();
    }
}

impl Lines for Words {
    fn rest(&self, _line: u32, rest: &str) {
        let mut text = lock(&self.text);
        let begins = rest.starts_with(char::is_whitespace);
        let rest = plain(rest);
        if begins {
            // A late word, not the end of the one before.
            text.settled = joined(&text.settled, &rest);
            return;
        }
        // Made anew, so that growing leaves no copy behind.
        let mut settled = Zeroizing::new(String::with_capacity(text.settled.len() + rest.len()));
        settled.push_str(&text.settled);
        settled.push_str(&rest);
        text.settled = settled;
    }

    fn line(&self, mut line: LiveLine) {
        let mut text = lock(&self.text);
        let said = plain(&line.text);
        line.text.zeroize();
        if line.settled {
            text.settled = joined(&text.settled, &said);
            text.open = Zeroizing::default();
        } else if *text.open == *said {
            return;
        } else {
            text.open = said;
        }
        let words = DictationEvent::Words {
            settled: text.settled.clone(),
            partial: text.open.clone(),
        };
        drop(text);
        if self.shown {
            self.send(words);
        }
    }
}

/// A line break would send the message in many chats.
fn plain(text: &str) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity(text.len()));
    let text = text.trim().chars();
    out.extend(text.map(|c| if c.is_control() { ' ' } else { c }));
    out
}

/// Made anew each time, so that growing leaves no copy behind.
fn joined(before: &str, after: &str) -> Zeroizing<String> {
    let mut out = Zeroizing::new(String::with_capacity(before.len() + 1 + after.len()));
    out.push_str(before);
    let ends = (before.chars().next_back(), after.chars().next());
    if let (Some(last), Some(first)) = ends {
        if !(is_written_without_spaces(last) && is_written_without_spaces(first)) {
            out.push(' ');
        }
    }
    out.push_str(after);
    out
}

/// Chinese, Japanese and Thai, with their punctuation.
fn is_written_without_spaces(c: char) -> bool {
    matches!(
        c as u32,
        0x0E00..=0x0E7F
            | 0x3000..=0x30FF
            | 0x31F0..=0x31FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0xFF00..=0xFFEF
            | 0x20000..=0x3FFFF
    )
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_joined_as_each_script_wants_it() {
        for (before, after, whole) in [
            ("", "Yes.", "Yes."),
            ("Yes.", "", "Yes."),
            ("Yes.", "No.", "Yes. No."),
            ("சரி.", "Send it.", "சரி. Send it."),
            ("はい。", "そうです。", "はい。そうです。"),
            ("你好。", "再见。", "你好。再见。"),
            ("สวัสดี", "ครับ", "สวัสดีครับ"),
            ("はい。", "OK.", "はい。 OK."),
            ("네.", "좋아요.", "네. 좋아요."),
        ] {
            assert_eq!(*joined(before, after), whole);
        }
    }

    #[test]
    fn no_line_break_is_left() {
        assert_eq!(*plain(" one\ntwo\r "), "one two");
    }

    #[test]
    fn debug_text_hides_what_was_dictated() {
        let words = DictationEvent::Words {
            settled: Zeroizing::new("marker".into()),
            partial: Zeroizing::new("marker".into()),
        };
        let ended = DictationEvent::Ended(Some(AppError::internal("marker")));
        let event = Event::Dictation(words);
        assert!(!format!("{event:?} {ended:?}").contains("marker"));
    }

    #[test]
    fn a_late_word_keeps_its_space_and_the_end_of_a_word_has_none() {
        let words = Words::new(std::sync::Arc::new(|_| {}), false);
        lock(&words.text).settled = Zeroizing::new("to say like".into());
        words.rest(0, " that");
        words.rest(0, "'s");
        assert_eq!(&**words.all(), "to say like that's");
    }
}
