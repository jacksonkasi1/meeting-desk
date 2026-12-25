//! Live words that a better listener than this Mac's model has written. They
//! become the finished transcript, so nobody guesses at the same speech again.

use crate::languages;
use md_store::Store;
use md_types::{AppError, Result, Span};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// One line. Times are on the meeting timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
    /// It came from the sound of the Mac, not from a microphone.
    pub computer: bool,
}

/// Where a job finds them. Encrypted like everything else, and gone with it.
const STAGE: &str = "live-words";
const AT_ONCE: usize = 200;

pub fn save(store: &Store, job: &str, lines: &[Kept]) -> Result<()> {
    for (i, part) in lines.chunks(AT_ONCE).enumerate() {
        let part = serde_json::to_vec(part)
            .map_err(|_| AppError::internal("Live words could not be kept."))?;
        store.save_checkpoint(job, STAGE, &i.to_string(), &Zeroizing::new(part))?;
    }
    Ok(())
}

pub fn load(store: &Store, job: &str) -> Result<Vec<Kept>> {
    let mut lines = vec![];
    for (_, part) in store.checkpoints(job, STAGE)? {
        let part: Vec<Kept> = serde_json::from_slice(&part)
            .map_err(|_| AppError::internal("Live words are damaged."))?;
        lines.extend(part);
    }
    Ok(lines)
}

/// The edges of a line are not exact.
const EDGE_MS: i64 = 300;

/// The speech that no line covers, without what is too short to be more than
/// a sound the listener rightly left out.
pub fn missed(speech: Vec<Span>, lines: &[Kept], at: impl Fn(i64) -> i64) -> Vec<Span> {
    let covered = |s: &Span| {
        let (from, to) = (at(s.start_ms), at(s.end_ms));
        let shared: i64 = lines
            .iter()
            .map(|l| to.min(l.end_ms + EDGE_MS) - from.max(l.start_ms - EDGE_MS))
            .filter(|shared| *shared > 0)
            .sum();
        shared * 2 >= to - from
    };
    let left: Vec<Span> = speech.into_iter().filter(|s| !covered(s)).collect();
    let long = |p: &Vec<Span>| p[p.len() - 1].end_ms - p[0].start_ms >= languages::MIN_PHRASE_MS;
    let phrases = languages::phrases(&left).into_iter().filter(long);
    phrases.flatten().collect()
}

/// The language a text is certainly in, by its letters. Latin letters say
/// nothing, and Hindi shares its own with others.
pub fn language(text: &str) -> Option<&'static str> {
    let of = |c: char| match c as u32 {
        0x980..=0x9FF => Some("bn"),
        0xA00..=0xA7F => Some("pa"),
        0xA80..=0xAFF => Some("gu"),
        0xB80..=0xBFF => Some("ta"),
        0xC00..=0xC7F => Some("te"),
        0xC80..=0xCFF => Some("kn"),
        0xD00..=0xD7F => Some("ml"),
        0x900..=0x97F => Some("hi"),
        _ => None,
    };
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    let first = text.chars().find_map(of)?;
    let own = text.chars().filter(|c| of(*c) == Some(first)).count();
    (own * 2 > letters).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start_ms: i64, end_ms: i64) -> Kept {
        Kept {
            start_ms,
            end_ms,
            text: "x".into(),
            computer: false,
        }
    }

    #[test]
    fn only_speech_that_nobody_wrote_down_is_missed() {
        let span = |start_ms, end_ms| Span { start_ms, end_ms };
        let speech = vec![
            span(0, 2000),
            span(3000, 3400),
            span(5000, 7000),
            span(9000, 11_000),
        ];
        let lines = [line(10_100, 12_200), line(19_000, 21_000)];
        assert_eq!(missed(speech, &lines, |ms| ms + 10_000), [span(5000, 7000)]);
    }

    #[test]
    fn letters_tell_the_language_when_they_can() {
        assert_eq!(language("ஹலோ நான் பேசுறது"), Some("ta"));
        assert_eq!(language("நான் ஒரு meeting பத்தி பேசுறேன்"), Some("ta"));
        assert_eq!(language("Hello, this is the branch"), None);
        assert_eq!(language("The word வணக்கம் means a greeting"), None);
    }
}
