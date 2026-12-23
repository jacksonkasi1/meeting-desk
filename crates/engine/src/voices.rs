//! A second opinion on who spoke. The diarizer can miss a change of speaker
//! when a reply follows quickly, so each sentence's voice is compared with
//! the voices already known in this meeting.

use crate::align::{Heard, Turn};
use crate::speakers::cosine;

/// Shorter sentences give an unreliable voice comparison.
const MIN_MS: i64 = 1_200;
/// Enough to characterise a sentence.
const MAX_MS: i64 = 8_000;
const PAUSE_MS: i64 = 300;
/// How much better another voice must match before the diarizer is overruled.
const CLEARLY_OTHER: f32 = 0.2;
const DOUBTFUL: f32 = 0.05;
const RECOGNISED: f32 = 0.5;

/// Sentences long enough to check, as (start, end) on the meeting timeline.
pub fn sentences(heard: &[Heard]) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = Vec::new();
    let mut open = false;
    for h in heard {
        for w in &h.segment.words {
            match out.last_mut() {
                Some(s) if open && w.start_ms - s.1 < PAUSE_MS && w.end_ms - s.0 <= MAX_MS => {
                    s.1 = w.end_ms.max(s.1)
                }
                _ => out.push((w.start_ms, w.end_ms)),
            }
            open = !w.text.trim_end().ends_with(['.', '?', '!', '।']);
        }
        open = false;
    }
    out.retain(|s| s.1 - s.0 >= MIN_MS);
    out
}

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Agrees,
    /// Two voices match about equally well.
    Doubtful,
    Other(usize),
}

pub fn judge(voice: &[f32], assigned: Option<usize>, known: &[Vec<f32>]) -> Verdict {
    let score = |s: usize| known.get(s).map_or(-1.0, |k| cosine(voice, k));
    let Some(best) = (0..known.len()).max_by(|a, b| score(*a).total_cmp(&score(*b))) else {
        return Verdict::Agrees;
    };
    if assigned == Some(best) {
        return Verdict::Agrees;
    }
    let lead = assigned.map_or(CLEARLY_OTHER, |a| score(best) - score(a));
    if lead >= CLEARLY_OTHER && score(best) >= RECOGNISED {
        Verdict::Other(best)
    } else if lead >= DOUBTFUL {
        Verdict::Doubtful
    } else {
        Verdict::Agrees
    }
}

/// The only speaker during a stretch, or None if there are several: overlap
/// is reported as such, not settled by voice.
pub fn sole_speaker(turns: &[Turn], start: i64, end: i64) -> Option<Option<usize>> {
    let mut found: Vec<(Option<usize>, i64)> = Vec::new();
    for t in turns {
        let shared = end.min(t.end_ms) - start.max(t.start_ms);
        if shared > 0 {
            match found.iter_mut().find(|f| f.0 == t.speaker) {
                Some(f) => f.1 += shared,
                None => found.push((t.speaker, shared)),
            }
        }
    }
    found.retain(|f| f.1 * 5 > end - start);
    match found.as_slice() {
        [] => Some(None),
        [one] => Some(one.0),
        _ => None,
    }
}

/// Gives a stretch of time to one speaker.
pub fn reassign(turns: &mut Vec<Turn>, start: i64, end: i64, speaker: usize) {
    let mut out = Vec::with_capacity(turns.len() + 2);
    for t in turns.drain(..) {
        if t.start_ms < start.min(t.end_ms) {
            out.push(Turn {
                end_ms: t.end_ms.min(start),
                ..t
            });
        }
        if t.end_ms > end.max(t.start_ms) {
            out.push(Turn {
                start_ms: t.start_ms.max(end),
                ..t
            });
        }
    }
    out.push(Turn {
        start_ms: start,
        end_ms: end,
        speaker: Some(speaker),
    });
    out.sort_by_key(|t| t.start_ms);
    *turns = out;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(start_ms: i64, end_ms: i64, s: usize) -> Turn {
        Turn {
            start_ms,
            end_ms,
            speaker: Some(s),
        }
    }

    #[test]
    fn overrules_only_on_clear_evidence() {
        let known = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
        assert_eq!(judge(&[0.1, 1.0], Some(0), &known), Verdict::Other(1));
        assert_eq!(judge(&[1.0, 0.1], Some(0), &known), Verdict::Agrees);
        assert_eq!(judge(&[0.65, 0.75], Some(0), &known), Verdict::Doubtful);
        assert_eq!(judge(&[0.0, 1.0], None, &known), Verdict::Other(1));
    }

    #[test]
    fn reassigning_cuts_the_surrounding_turn() {
        let mut t = vec![turn(0, 10_000, 0), turn(12_000, 13_000, 1)];
        reassign(&mut t, 4000, 6000, 1);
        assert_eq!(
            t,
            vec![
                turn(0, 4000, 0),
                turn(4000, 6000, 1),
                turn(6000, 10_000, 0),
                turn(12_000, 13_000, 1)
            ]
        );
    }

    #[test]
    fn overlap_has_no_sole_speaker() {
        let t = [turn(0, 5000, 0), turn(1000, 5000, 1)];
        assert_eq!(sole_speaker(&t, 1000, 4000), None);
        assert_eq!(sole_speaker(&t, 0, 1100), Some(Some(0)));
        assert_eq!(sole_speaker(&t, 9000, 9900), Some(None));
    }
}
