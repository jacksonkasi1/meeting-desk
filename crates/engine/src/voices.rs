//! A second opinion on who spoke. The diarizer can miss a change of speaker
//! when a reply follows quickly, so each sentence's voice is compared with
//! the voices already known in this meeting.

use crate::align::{Heard, Turn};
use crate::speakers::cosine;
use md_types::VoiceScale;

/// Shorter sentences give an unreliable voice comparison.
const MIN_MS: i64 = 1_200;
/// Enough to characterise a sentence.
const MAX_MS: i64 = 8_000;
const PAUSE_MS: i64 = 300;
/// How much better another voice must match before the diarizer is overruled.
const CLEARLY_OTHER: f32 = 0.2;
const DOUBTFUL: f32 = 0.05;
const RECOGNISED: f32 = 0.5;
/// The diarizer heard somebody but could not say who. Then a weaker match will
/// do, if it fits one person better than all others.
const LIKELY: f32 = 0.35;
const BETTER: f32 = 0.1;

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

/// `scale` is that of the model the voices were characterised with.
pub fn judge(
    voice: &[f32],
    assigned: Option<usize>,
    known: &[Vec<f32>],
    scale: VoiceScale,
) -> Verdict {
    let score = |s: usize| match known.get(s) {
        Some(k) if !k.is_empty() => scale.apply(cosine(voice, k)),
        _ => -1.0,
    };
    let Some(best) = (0..known.len()).max_by(|a, b| score(*a).total_cmp(&score(*b))) else {
        return Verdict::Agrees;
    };
    if score(best) <= -1.0 {
        return Verdict::Agrees;
    }
    if assigned == Some(best) {
        return Verdict::Agrees;
    }
    let Some(assigned) = assigned else {
        let others = (0..known.len()).filter(|s| *s != best).map(score);
        let next = others.fold(-1.0, f32::max);
        return if score(best) >= LIKELY && score(best) - next >= BETTER {
            Verdict::Other(best)
        } else {
            Verdict::Agrees
        };
    };
    let lead = score(best) - score(assigned);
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

/// Leaves out unnamed voices while a known person speaks: they are echoes or
/// pieces of that person, and would make plain sentences look like overlap.
pub fn drop_echoes(turns: &mut Vec<Turn>) {
    let people: Vec<Turn> = turns
        .iter()
        .filter(|t| t.speaker.is_some())
        .copied()
        .collect();
    let mut out = Vec::with_capacity(turns.len());
    for t in turns.drain(..) {
        let mut rest = vec![t];
        if t.speaker.is_none() {
            for p in &people {
                rest = rest
                    .into_iter()
                    .flat_map(|r| {
                        let before = Turn {
                            end_ms: r.end_ms.min(p.start_ms),
                            ..r
                        };
                        let after = Turn {
                            start_ms: r.start_ms.max(p.end_ms),
                            ..r
                        };
                        // Without a shared moment, one of them is all of it.
                        if r.end_ms <= p.start_ms || r.start_ms >= p.end_ms {
                            [Some(r), None]
                        } else {
                            [Some(before), Some(after)]
                        }
                    })
                    .flatten()
                    .filter(|r| r.end_ms > r.start_ms)
                    .collect();
            }
        }
        out.extend(rest);
    }
    out.sort_by_key(|t| t.start_ms);
    *turns = out;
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

    /// With the default model.
    fn judge(voice: &[f32], assigned: Option<usize>, known: &[Vec<f32>]) -> Verdict {
        super::judge(voice, assigned, known, VoiceScale::default())
    }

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
        assert_eq!(judge(&[0.7, 0.71], None, &known), Verdict::Agrees);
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
    fn an_unnamed_voice_counts_only_where_nobody_else_speaks() {
        let nobody = |start_ms, end_ms| Turn {
            speaker: None,
            ..turn(start_ms, end_ms, 0)
        };
        let mut t = vec![turn(0, 4000, 0), nobody(3000, 9000), turn(5000, 6000, 1)];
        drop_echoes(&mut t);
        assert_eq!(
            t,
            [
                turn(0, 4000, 0),
                nobody(4000, 5000),
                turn(5000, 6000, 1),
                nobody(6000, 9000)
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
