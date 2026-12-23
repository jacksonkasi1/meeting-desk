//! Finds one utterance picked up by several microphones. Requires matching
//! words at the same time; level alone never removes anything.

use crate::align::{flag, Passage};
use md_types::ReviewReason;
use std::collections::HashMap;

/// Clock differences between devices plus word-time error.
const SLACK_MS: i64 = 1_500;
const SAME_TEXT: f32 = 0.75;
const SIMILAR_TEXT: f32 = 0.5;
/// The direct microphone is this much louder than one across the table.
const CLEARLY_LOUDER_DB: f32 = 6.0;

/// Removes the quieter copy of clear duplicates and flags doubtful ones.
/// Returns the number removed. Passages must be sorted by start time.
///
/// Of a call and a microphone, the call has the original, however loud the
/// loudspeakers are.
pub fn resolve(passages: &mut Vec<Passage>, is_call: impl Fn(u32) -> bool) -> usize {
    let tokens: Vec<Vec<String>> = passages.iter().map(|p| tokenize(&p.text)).collect();
    let longest = passages
        .iter()
        .map(|p| p.end_ms - p.start_ms)
        .max()
        .unwrap_or(0);
    let mut removed = vec![false; passages.len()];
    for a in 0..passages.len() {
        for b in a + 1..passages.len() {
            if passages[b].start_ms > passages[a].start_ms + longest + SLACK_MS {
                break;
            }
            if removed[a] || removed[b] || !comparable(&passages[a], &passages[b]) {
                continue;
            }
            // Contained in the quieter copy means nothing is lost by removing it.
            let calls = (is_call(passages[a].track), is_call(passages[b].track));
            let certain = calls.0 != calls.1;
            let first = if certain {
                calls.0
            } else {
                passages[a].level_db >= passages[b].level_db
            };
            let (loud, quiet) = if first { (a, b) } else { (b, a) };
            let copied = containment(&tokens[quiet], &tokens[loud]);
            if copied >= SAME_TEXT && tokens[quiet].len() >= 2 {
                removed[quiet] = true;
                if !certain
                    && passages[loud].level_db - passages[quiet].level_db < CLEARLY_LOUDER_DB
                {
                    flag(&mut passages[loud], ReviewReason::PossibleDuplicate);
                }
            } else if copied.max(containment(&tokens[loud], &tokens[quiet])) >= SIMILAR_TEXT
                && tokens[quiet].len().min(tokens[loud].len()) >= 3
            {
                flag(&mut passages[a], ReviewReason::PossibleDuplicate);
                flag(&mut passages[b], ReviewReason::PossibleDuplicate);
            }
        }
    }
    let mut keep = removed.iter().map(|r| !r);
    passages.retain(|_| keep.next().unwrap_or(true));
    removed.iter().filter(|r| **r).count()
}

fn comparable(a: &Passage, b: &Passage) -> bool {
    a.track != b.track && a.start_ms < b.end_ms + SLACK_MS && b.start_ms < a.end_ms + SLACK_MS
}

/// Lowercase words without punctuation. Combining marks stay, so Hindi and
/// Tamil words keep their vowels.
fn tokenize(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| c.is_ascii_punctuation() || "।…“”‘’".contains(c))
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// Share of `part`'s words found in `whole`, counting repeats.
fn containment(part: &[String], whole: &[String]) -> f32 {
    if part.is_empty() {
        return 0.0;
    }
    let mut left: HashMap<&str, usize> = HashMap::new();
    for w in whole {
        *left.entry(w).or_default() += 1;
    }
    let found = part
        .iter()
        .filter(|w| match left.get_mut(w.as_str()) {
            Some(n) if *n > 0 => {
                *n -= 1;
                true
            }
            _ => false,
        })
        .count();
    found as f32 / part.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(track: u32, start_ms: i64, text: &str, level_db: f32) -> Passage {
        Passage {
            track,
            start_ms,
            end_ms: start_ms + 2000,
            speaker: Some(track as usize),
            text: text.into(),
            language: None,
            review: vec![],
            level_db,
        }
    }

    #[test]
    fn leaked_speech_is_removed_from_the_quieter_microphone() {
        let mut v = vec![
            p(0, 0, "Please send the report today.", -18.0),
            p(1, 200, "please send the report today", -40.0),
        ];
        assert_eq!(resolve(&mut v, |_| false), 1);
        assert_eq!((v.len(), v[0].track), (1, 0));
        assert!(v[0].review.is_empty());
    }

    #[test]
    fn a_call_keeps_its_own_words_however_loud_the_loudspeakers_are() {
        let mut v = vec![
            p(0, 0, "Please send the report today.", -18.0),
            p(1, 200, "please send the report today", -40.0),
        ];
        assert_eq!(resolve(&mut v, |track| track == 1), 1);
        assert_eq!((v.len(), v[0].track), (1, 1));
        assert!(v[0].review.is_empty());
    }

    #[test]
    fn works_for_tamil_and_flags_similar_levels() {
        let mut v = vec![
            p(0, 0, "அறிக்கையை இன்று அனுப்புங்கள்.", -20.0),
            p(1, 0, "அறிக்கையை இன்று அனுப்புங்கள்", -22.0),
        ];
        assert_eq!(resolve(&mut v, |_| false), 1);
        assert_eq!(v[0].review, vec![ReviewReason::PossibleDuplicate]);
    }

    #[test]
    fn different_people_talking_together_are_both_kept() {
        let mut v = vec![
            p(0, 0, "Can we close this today?", -18.0),
            p(1, 100, "I disagree with that figure", -19.0),
        ];
        assert_eq!(resolve(&mut v, |_| false), 0);
        assert!(v.iter().all(|p| p.review.is_empty()));
    }

    #[test]
    fn same_words_later_or_on_one_track_are_kept() {
        let mut v = vec![
            p(0, 0, "yes I agree", -18.0),
            p(0, 500, "yes I agree", -18.0),
            p(1, 60_000, "yes I agree", -30.0),
        ];
        assert_eq!(resolve(&mut v, |_| false), 0);
    }

    #[test]
    fn a_short_reply_is_not_mistaken_for_leakage() {
        let mut v = vec![p(0, 0, "Yes.", -18.0), p(1, 300, "Yes.", -30.0)];
        assert_eq!(resolve(&mut v, |_| false), 0);
    }
}
