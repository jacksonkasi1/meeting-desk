//! Sends an answer while it is written, for someone who is reading along.

use crate::thinking;
use md_types::Result;
use md_worker_core::protocol::Response;
use md_worker_core::Send;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

/// About fifteen times a second. More would only keep the window busy.
const EVERY: Duration = Duration::from_millis(66);

pub struct Live<'a> {
    send: &'a mut Send<'a>,
    last: Option<Instant>,
}

impl<'a> Live<'a> {
    pub fn new(send: &'a mut Send<'a>) -> Self {
        Self { send, last: None }
    }

    /// `text` is everything the model has written.
    pub fn written(&mut self, text: &[u8]) -> Result<()> {
        if self.last.is_some_and(|at| at.elapsed() < EVERY) {
            return Ok(());
        }
        let text = whole(text);
        let Some(visible) = thinking::visible(&text) else {
            return Ok(());
        };
        self.last = Some(Instant::now());
        (self.send)(Response::Partial(Zeroizing::new(visible.to_owned())))
    }
}

/// Without the beginning of a letter whose other bytes are still to come.
fn whole(text: &[u8]) -> Zeroizing<String> {
    let mut end = text.len();
    if let Some(last) = text.utf8_chunks().last() {
        let bad = last.invalid();
        let unfinished = std::str::from_utf8(bad).is_err_and(|e| e.error_len().is_none());
        if unfinished {
            end -= bad.len();
        }
    }
    Zeroizing::new(String::from_utf8_lossy(&text[..end]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_is_never_cut() {
        let text = "நேரம்";
        for end in 0..=text.len() {
            let shown = whole(&text.as_bytes()[..end]);
            assert!(text.starts_with(shown.as_str()), "{end}");
        }
        assert_eq!(whole(text.as_bytes()).as_str(), text);
        assert_eq!(whole(b"a\xFFb").as_str(), "a\u{FFFD}b");
    }

    #[test]
    fn it_is_not_sent_too_often_and_never_with_thoughts() {
        let mut sent = vec![];
        let mut send = |r: Response| {
            let Response::Partial(text) = r else {
                panic!("another response");
            };
            sent.push(text.to_string());
            Ok(())
        };
        let mut live = Live::new(&mut send);
        live.written(b"<think>secret").unwrap();
        live.written(b"<think>secret</think>").unwrap();
        for text in ["a", "ab", "abc"] {
            live.written(format!("<think>secret</think>{text}").as_bytes())
                .unwrap();
        }
        std::thread::sleep(EVERY);
        live.written(b"<think>secret</think>abcd").unwrap();
        assert!(sent.iter().all(|t| !t.contains("secret")), "{sent:?}");
        assert_eq!(sent, ["a", "abcd"]);
    }
}
