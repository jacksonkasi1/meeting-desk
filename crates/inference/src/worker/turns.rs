//! Second look at diarized turns.
//!
//! The segmentation model sometimes gives two similar voices that answer each
//! other quickly the same label inside its 10 s window, and clustering cannot
//! undo that. Cutting turns at pauses and comparing each piece with the other
//! turns of its speaker can.

use md_types::{SpeakerTurn, VoiceScale};

/// Pauses up to this length do not end a turn.
const JOIN_MS: i64 = 500;
/// Shorter stretches do not describe a voice well enough to move a turn.
const MIN_ALONE_MS: i64 = 1000;
/// How much closer another speaker must be before a turn is moved to them.
const LEAD: f32 = 0.1;
/// And how close at least, as cosine similarity.
const CLOSE: f32 = 0.5;
/// Someone who says less than this may be a piece of another voice.
const BRIEF_MS: f32 = 8_000.0;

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

/// Gives one number to the numbers that are one voice. The likest two are
/// joined first, and what is known about a voice grows with each step, so that
/// later decisions rest on more speech. `most` is the largest number of people
/// there can be.
pub fn join_voices(
    turns: &mut [SpeakerTurn],
    voices: &[Option<Voice>],
    scale: VoiceScale,
    most: Option<u32>,
) {
    let mut known: Vec<Known> = Vec::new();
    for (turn, voice) in turns.iter().zip(voices) {
        let Some(voice) = voice else { continue };
        let print = voice.print.iter().map(|p| p * voice.weight).collect();
        let more = Known {
            numbers: vec![turn.speaker],
            sum: print,
            ms: voice.weight,
        };
        match known.iter_mut().find(|k| k.numbers[0] == turn.speaker) {
            Some(k) => k.add(more),
            None => known.push(more),
        }
    }
    let mut pairs: Vec<Vec<f32>> = known
        .iter()
        .map(|a| known.iter().map(|b| a.like(b)).collect())
        .collect();
    while let Some((a, b, likeness)) = closest(&pairs) {
        let too_many = most.is_some_and(|most| most > 0 && known.len() > most as usize);
        // Half way between strangers and one person is enough for a voice
        // that was heard only briefly.
        let brief = known[a].ms.min(known[b].ms) < BRIEF_MS;
        let needed = if brief {
            (scale.strangers + scale.same) / 2.0
        } else {
            scale.same
        };
        if likeness < needed && !too_many {
            // The likest two may both be well known, and a brief one be less
            // like anybody but still like enough.
            pairs[a][b] = f32::NEG_INFINITY;
            pairs[b][a] = f32::NEG_INFINITY;
            continue;
        }
        let gone = known.swap_remove(b);
        known[a].add(gone);
        pairs.swap_remove(b);
        for row in &mut pairs {
            row.swap_remove(b);
        }
        for other in 0..known.len() {
            let likeness = known[a].like(&known[other]);
            pairs[a][other] = likeness;
            pairs[other][a] = likeness;
        }
    }
    for turn in turns {
        if let Some(k) = known.iter().find(|k| k.numbers.contains(&turn.speaker)) {
            turn.speaker = k.numbers[0];
        }
    }
}

struct Known {
    /// Those the diarizer gave it.
    numbers: Vec<u32>,
    /// Its prints, each as often as it lasted.
    sum: Vec<f32>,
    ms: f32,
}

impl Known {
    fn add(&mut self, other: Self) {
        let new = other.numbers.iter().filter(|n| !self.numbers.contains(n));
        let new: Vec<u32> = new.copied().collect();
        self.numbers.extend(new);
        self.sum
            .iter_mut()
            .zip(&other.sum)
            .for_each(|(s, p)| *s += p);
        self.ms += other.ms;
    }

    fn like(&self, other: &Self) -> f32 {
        let product = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
        let lengths = product(&self.sum, &self.sum) * product(&other.sum, &other.sum);
        product(&self.sum, &other.sum) / lengths.sqrt().max(f32::EPSILON)
    }
}

/// The likest two that are still in question (a < b).
fn closest(pairs: &[Vec<f32>]) -> Option<(usize, usize, f32)> {
    let mut best: Option<(usize, usize, f32)> = None;
    for (a, row) in pairs.iter().enumerate() {
        for (b, likeness) in row.iter().copied().enumerate().skip(a + 1) {
            if likeness.is_finite() && best.is_none_or(|(_, _, l)| likeness > l) {
                best = Some((a, b, likeness));
            }
        }
    }
    best
}

/// Moves turns whose voice clearly belongs to another speaker.
pub fn correct(turns: &mut [SpeakerTurn], voices: &[Option<Voice>], scale: VoiceScale) {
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
                normalise(&mut sum)
                    .then(|| {
                        sum.iter()
                            .zip(&voice.print)
                            .map(|(a, b)| a * b)
                            .sum::<f32>()
                    })
                    .map(|likeness| scale.apply(likeness))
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
        correct(&mut turns, &voices, VoiceScale::default());
        let speakers: Vec<u32> = turns.iter().map(|t| t.speaker).collect();
        assert_eq!(speakers, [0, 1, 0, 1, 1, 0]);
    }

    #[test]
    fn a_speaker_with_one_turn_is_kept() {
        let mut turns = vec![turn(0, 900, 0), turn(1000, 1900, 0), turn(2000, 2900, 1)];
        correct(
            &mut turns,
            &[voice(1.0, 0.0), voice(1.0, 0.0), voice(1.0, 0.1)],
            VoiceScale::default(),
        );
        assert_eq!(turns[2].speaker, 1);
    }

    const TITANET: VoiceScale = VoiceScale {
        strangers: 0.5,
        same: 0.7,
    };

    /// A voice this many degrees from the first axis.
    fn at(degrees: f32, ms: f32) -> Option<Voice> {
        let print = vec![degrees.to_radians().cos(), degrees.to_radians().sin()];
        Some(Voice { print, weight: ms })
    }

    fn joined(voices: &[Option<Voice>], most: Option<u32>) -> Vec<u32> {
        let turns = |i: usize| turn(i as i64 * 1000, i as i64 * 1000 + 900, i as u32);
        let mut turns: Vec<_> = (0..voices.len()).map(turns).collect();
        join_voices(&mut turns, voices, TITANET, most);
        turns.iter().map(|t| t.speaker).collect()
    }

    #[test]
    fn pieces_of_one_voice_become_one_and_strangers_stay_apart() {
        // cos 20 = 0.94, cos 30 = 0.87, cos 60 = 0.5
        let two = [at(0.0, 9e3), at(75.0, 9e3), at(20.0, 9e3), at(105.0, 9e3)];
        assert_eq!(joined(&two, None), [0, 1, 0, 1]);
        // As alike as strangers ever are.
        assert_eq!(joined(&[at(0.0, 9e3), at(60.0, 9e3)], None), [0, 1]);
        assert_eq!(joined(&[at(0.0, 9e3), None, at(5.0, 9e3)], None), [0, 1, 0]);
        assert_eq!(joined(&[], None), [0u32; 0]);
    }

    #[test]
    fn a_brief_voice_needs_less_likeness() {
        // cos 50 = 0.64
        assert_eq!(joined(&[at(0.0, 9e3), at(50.0, 9e3)], None), [0, 1]);
        assert_eq!(joined(&[at(0.0, 9e3), at(50.0, 2e3)], None), [0, 0]);
        let far = [at(0.0, 9e3), at(50.0, 9e3), at(180.0, 2e3)];
        assert_eq!(joined(&far, None), [0, 1, 2], "it is like nobody");
        // The likest two are both well known; the third belongs to the first.
        let third = [at(0.0, 9e3), at(47.0, 9e3), at(-50.0, 2e3)];
        assert_eq!(joined(&third, None), [0, 1, 0]);
    }

    #[test]
    fn there_are_never_more_people_than_were_expected() {
        let three = [at(0.0, 9e3), at(80.0, 9e3), at(180.0, 9e3)];
        assert_eq!(joined(&three, Some(3)), [0, 1, 2]);
        assert_eq!(joined(&three, Some(2)), [0, 0, 2]);
        assert_eq!(joined(&three, Some(0)), [0, 1, 2]);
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
