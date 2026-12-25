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

/// The speech of a track that no line of its side covers, without what is too
/// short to be more than a sound the listener rightly left out. `computer`
/// says which side the track holds.
///
/// A line of the other side covers nothing: the live listener follows one
/// side at a time, the person at the Mac first, so what the computer played
/// under their words is still unwritten, and so is what they said while a
/// line was wrongly taken to be the computer's. Only the part of a stretch
/// that no line covers is left: a video is one long stretch of speech.
pub fn missed(
    speech: Vec<Span>,
    lines: &[Kept],
    computer: bool,
    at: impl Fn(i64) -> i64,
) -> Vec<Span> {
    let mut left: Vec<Span> = vec![];
    for s in speech {
        let (from, to) = (at(s.start_ms), at(s.end_ms));
        // Back from the meeting's time to the track's own.
        let local = |ms: i64| s.start_ms + (ms - from);
        let mut open = from;
        let mut own: Vec<&Kept> = lines.iter().filter(|l| l.computer == computer).collect();
        own.sort_by_key(|l| l.start_ms);
        for line in own {
            let (start, end) = (line.start_ms - EDGE_MS, line.end_ms + EDGE_MS);
            if end <= open || start >= to {
                continue;
            }
            if start > open {
                left.push(Span {
                    start_ms: local(open),
                    end_ms: local(start),
                });
            }
            open = open.max(end);
        }
        if open < to {
            left.push(Span {
                start_ms: local(open),
                end_ms: s.end_ms,
            });
        }
    }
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
        let found = missed(speech, &lines, false, |ms| ms + 10_000);
        assert_eq!(found, [span(5000, 7000)]);
    }

    #[test]
    fn a_line_of_the_other_side_covers_nothing() {
        let span = |start_ms, end_ms| Span { start_ms, end_ms };
        let computer = |start_ms, end_ms| Kept {
            computer: true,
            ..line(start_ms, end_ms)
        };
        // A video played all the time, and the person spoke from 4 to 7 s.
        let lines = [computer(0, 4000), line(4000, 7000), computer(7200, 12_000)];
        // On the microphone nothing is missing, though only their own line
        // covers it. Without it, their words are written after the recording.
        let own = vec![span(4100, 6900)];
        assert_eq!(missed(own.clone(), &lines, false, |ms| ms), []);
        assert_eq!(missed(own.clone(), &lines[..1], false, |ms| ms), own);
        let others = [computer(0, 12_000)];
        assert_eq!(missed(own.clone(), &others, false, |ms| ms), own);
        // Of the video, only what it said under the person is missing.
        let video = vec![span(0, 12_000)];
        assert_eq!(missed(video, &lines, true, |ms| ms), [span(4300, 6900)]);
    }

    #[test]
    fn letters_tell_the_language_when_they_can() {
        assert_eq!(language("ஹலோ நான் பேசுறது"), Some("ta"));
        assert_eq!(language("நான் ஒரு meeting பத்தி பேசுறேன்"), Some("ta"));
        assert_eq!(language("Hello, this is the branch"), None);
        assert_eq!(language("The word வணக்கம் means a greeting"), None);
    }
}
