//! Second look at diarized turns.
//!
//! The segmentation model sometimes gives two similar voices that answer each
//! other quickly the same label inside its 10 s window, and clustering cannot
//! undo that. Cutting turns at pauses and comparing each piece with the other
//! turns of its speaker can.

use md_types::SpeakerTurn;

/// Pauses up to this length do not end a turn.
const JOIN_MS: i64 = 500;
/// Shorter stretches do not describe a voice well enough to move a turn.
const MIN_ALONE_MS: i64 = 1000;
/// How much closer another speaker must be before a turn is moved to them.
const LEAD: f32 = 0.1;
/// And how close at least, as cosine similarity.
const CLOSE: f32 = 0.5;

pub struct Voice {
    /// L2-normalised.
    pub print: Vec<f32>,
    pub weight: f32,
}

/// Cuts a turn at its pauses, given as sorted (start, end) times inside it.
/// Pieces too short to recognise a voice stay attached to the one before.
pub fn cut(turn: SpeakerTurn, pauses: &[(i64, i64)]) -> Vec<SpeakerTurn> {
    let mut pieces = Vec::new();
    let mut rest = turn;
    for &(start_ms, end_ms) in pauses {
        let long_enough =
            start_ms - rest.start_ms >= MIN_ALONE_MS && turn.end_ms - end_ms >= MIN_ALONE_MS;
        if long_enough {
            pieces.push(SpeakerTurn {
                end_ms: start_ms,
                ..rest
            });
            rest.start_ms = end_ms;
        }
    }
    pieces.push(rest);
    pieces
}

/// The longest part of a turn without another speaker, if long enough.
pub fn longest_alone(turns: &[SpeakerTurn], index: usize) -> Option<(i64, i64)> {
    let turn = turns[index];
    let mut best = (0, 0);
    let mut from = turn.start_ms;
    let mut others: Vec<_> = turns
        .iter()
        .filter(|t| t.speaker != turn.speaker)
        .filter(|t| t.start_ms < turn.end_ms && t.end_ms > turn.start_ms)
        .map(|t| (t.start_ms, t.end_ms))
        .collect();
    others.sort_unstable();
    others.push((turn.end_ms, turn.end_ms));
    for (start, end) in others {
        if start - from > best.1 - best.0 {
            best = (from, start);
        }
        from = from.max(end);
    }
    (best.1 - best.0 >= MIN_ALONE_MS).then_some(best)
}

/// Moves turns whose voice clearly belongs to another speaker.
pub fn correct(turns: &mut [SpeakerTurn], voices: &[Option<Voice>]) {
    let speakers = turns.iter().map(|t| t.speaker + 1).max().unwrap_or(0);
    // A second pass profits from the corrections of the first.
    for _ in 0..2 {
        let before: Vec<u32> = turns.iter().map(|t| t.speaker).collect();
        for (index, voice) in voices.iter().enumerate() {
            let Some(voice) = voice else { continue };
            let likeness = |speaker: u32| {
                let mut sum = vec![0.0; voice.print.len()];
                for (other, v) in voices.iter().enumerate() {
                    if let (Some(v), true) = (v, other != index && before[other] == speaker) {
                        sum.iter_mut()
                            .zip(&v.print)
                            .for_each(|(s, p)| *s += p * v.weight);
                    }
                }
                normalise(&mut sum).then(|| {
                    sum.iter()
                        .zip(&voice.print)
                        .map(|(a, b)| a * b)
                        .sum::<f32>()
                })
            };
            // The only turn of a speaker has nothing to be compared with.
            let Some(own) = likeness(before[index]) else {
                continue;
            };
            let best = (0..speakers)
                .filter(|speaker| *speaker != before[index])
                .filter_map(|speaker| Some((speaker, likeness(speaker)?)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((speaker, value)) = best {
                if value > CLOSE && value > own + LEAD {
                    turns[index].speaker = speaker;
                }
            }
        }
    }
}

/// Joins turns across short pauses and numbers speakers by first appearance.
pub fn tidy(turns: Vec<SpeakerTurn>) -> Vec<SpeakerTurn> {
    let mut order: Vec<u32> = Vec::new();
    let mut out: Vec<SpeakerTurn> = Vec::new();
    for mut turn in turns {
        let known = order.iter().position(|&o| o == turn.speaker);
        turn.speaker = known.unwrap_or_else(|| {
            order.push(turn.speaker);
            order.len() - 1
        }) as u32;
        let previous = out.iter_mut().rev().find(|t| t.speaker == turn.speaker);
        match previous {
            Some(p) if turn.start_ms - p.end_ms <= JOIN_MS => p.end_ms = p.end_ms.max(turn.end_ms),
            _ => out.push(turn),
        }
    }
    out
}

/// False when there is no direction to keep.
pub fn normalise(values: &mut [f32]) -> bool {
    let length = values.iter().map(|v| v * v).sum::<f32>().sqrt();
    let usable = length.is_finite() && length > f32::EPSILON;
    if usable {
        values.iter_mut().for_each(|v| *v /= length);
    }
    usable
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(start_ms: i64, end_ms: i64, speaker: u32) -> SpeakerTurn {
        SpeakerTurn {
            start_ms,
            end_ms,
            speaker,
        }
    }

    fn voice(x: f32, y: f32) -> Option<Voice> {
        let mut print = vec![x, y];
        normalise(&mut print);
        Some(Voice { print, weight: 1.0 })
    }

    #[test]
    fn moves_only_clear_mistakes() {
        let mut turns: Vec<_> = [0, 1, 0, 1, 0, 0]
            .iter()
            .enumerate()
            .map(|(i, s)| turn(i as i64 * 1000, i as i64 * 1000 + 900, *s))
            .collect();
        let voices = [
            voice(1.0, 0.0),
            voice(0.0, 1.0),
            voice(1.0, 0.1),
            voice(0.1, 1.0),
            voice(0.05, 1.0), // sounds like speaker 1
            None,
        ];
        correct(&mut turns, &voices);
        let speakers: Vec<u32> = turns.iter().map(|t| t.speaker).collect();
        assert_eq!(speakers, [0, 1, 0, 1, 1, 0]);
    }

    #[test]
    fn a_speaker_with_one_turn_is_kept() {
        let mut turns = vec![turn(0, 900, 0), turn(1000, 1900, 0), turn(2000, 2900, 1)];
        correct(
            &mut turns,
            &[voice(1.0, 0.0), voice(1.0, 0.0), voice(1.0, 0.1)],
        );
        assert_eq!(turns[2].speaker, 1);
    }

    #[test]
    fn cuts_at_pauses_between_long_pieces() {
        let pieces = cut(turn(0, 6000, 1), &[(500, 800), (3000, 3400), (5500, 5700)]);
        assert_eq!(pieces, [turn(0, 3000, 1), turn(3400, 6000, 1)]);
        assert_eq!(
            tidy(pieces),
            [turn(0, 6000, 0)],
            "joined again if nothing changed"
        );
    }

    #[test]
    fn overlap_is_left_out_of_a_voice() {
        let turns = [turn(0, 5000, 0), turn(1500, 2500, 1), turn(4500, 6000, 1)];
        assert_eq!(longest_alone(&turns, 0), Some((2500, 4500)));
        assert_eq!(longest_alone(&turns, 1), None);
        assert_eq!(longest_alone(&turns, 2), Some((5000, 6000)));
    }

    #[test]
    fn tidy_joins_pauses_keeps_overlap_and_renumbers() {
        let turns = vec![
            turn(0, 1000, 5),
            turn(900, 1500, 2),
            turn(1200, 2000, 5),
            turn(2600, 3000, 5),
        ];
        let expected = [turn(0, 2000, 0), turn(900, 1500, 1), turn(2600, 3000, 0)];
        assert_eq!(tidy(turns), expected);
    }
}
