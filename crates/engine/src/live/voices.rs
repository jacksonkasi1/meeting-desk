//! Tells voices apart while they speak, one line after another. A new voice
//! gets a number only after a clear sentence that resembles nobody, because
//! one person shown as two is worse than a line without a speaker.

use super::parts::whole;
use crate::speakers::{cosine, Side};
use md_types::VoiceScale;

/// Likeness to a voice from which a line belongs to it.
const SAME: f32 = 0.45;
/// Two numbered voices need more to become one.
const SAME_VOICES: f32 = 0.6;
/// Between this and [`SAME`] a short line proves nothing.
const OTHER: f32 = 0.3;
/// A voice that is still this much like a numbered one gets no number.
const NEW: f32 = 0.4;
/// Speech that says something about a voice.
const LEAST_MS: i64 = 1_000;
const SHORT_MS: i64 = 2_500;
/// One sentence of this length, or several lines together, make a new voice.
const SENTENCE_MS: i64 = 2_500;
const SEVERAL_MS: i64 = 6_000;
/// Voices kept in mind, with and without a number. The least heard one
/// without a number is forgotten first.
const MOST: usize = 24;

struct Voice {
    side: Side,
    number: Option<u32>,
    /// Sum of its voice prints, each weighted by its length.
    sum: Vec<f32>,
    ms: i64,
    longest: i64,
    lines: Vec<u32>,
}

/// The voices, and the measure of the model that made their prints.
#[derive(Default)]
pub struct Voices(Vec<Voice>, VoiceScale);

/// One settled line.
pub struct Said {
    pub line: u32,
    pub side: Side,
    /// How much speech there is.
    pub ms: i64,
    /// The line before, if this one goes on without a pause.
    pub goes_on: Option<u32>,
}

impl Voices {
    pub fn new(scale: VoiceScale) -> Self {
        Self(vec![], scale)
    }

    fn alike_by(&self, a: &[f32], b: &[f32]) -> f32 {
        self.1.apply(cosine(a, b))
    }

    /// Returns every line that has another number now.
    pub fn add(&mut self, said: &Said, print: Option<Vec<f32>>) -> Vec<(u32, u32)> {
        let Some(print) = print.filter(|_| said.ms >= LEAST_MS) else {
            return self.go_on(said);
        };
        let nearest = self
            .0
            .iter()
            .enumerate()
            .filter(|(_, v)| v.side == said.side)
            .map(|(i, v)| (i, self.alike_by(&print, &v.sum)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let i = match nearest {
            Some((i, alike)) if alike >= SAME => i,
            Some((_, alike)) if alike >= OTHER && said.ms < SHORT_MS => return self.go_on(said),
            _ => self.meet(said.side),
        };
        let voice = &mut self.0[i];
        let size = print.iter().map(|x| x * x).sum::<f32>().sqrt();
        let size = size.max(f32::EPSILON);
        voice.sum.resize(print.len(), 0.0);
        for (sum, x) in voice.sum.iter_mut().zip(&print) {
            *sum += x * said.ms as f32 / size;
        }
        voice.ms += said.ms;
        voice.longest = voice.longest.max(said.ms);
        voice.lines.push(said.line);
        let before = voice.number;
        let mut changed = self.join();
        changed.extend(self.number());
        if let Some(number) = before {
            changed.push((said.line, number));
        }
        // The same line may be named more than once; the last one counts.
        changed
            .into_iter()
            .map(|(line, _)| line)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter_map(|line| Some((line, self.of(line)?)))
            .collect()
    }

    /// These lines, with all their parts, turned out to be the person at the
    /// Mac.
    pub fn forget(&mut self, lines: &[u32]) {
        for v in &mut self.0 {
            v.lines.retain(|l| !lines.contains(&whole(*l)));
        }
        self.0.retain(|v| !v.lines.is_empty());
    }

    fn of(&self, line: u32) -> Option<u32> {
        self.0.iter().find(|v| v.lines.contains(&line))?.number
    }

    /// Too little to compare: the speaker of the line it carries on.
    fn go_on(&mut self, said: &Said) -> Vec<(u32, u32)> {
        let Some(before) = said.goes_on else {
            return vec![];
        };
        // Its last part, if it had several.
        let last = |v: &Voice| v.lines.last().copied().filter(|l| whole(*l) == before);
        let voice = self.0.iter_mut().filter(|v| last(v).is_some());
        let Some(voice) = voice.max_by_key(|v| last(v)) else {
            return vec![];
        };
        voice.lines.push(said.line);
        voice.number.map(|n| (said.line, n)).into_iter().collect()
    }

    fn meet(&mut self, side: Side) -> usize {
        if self.0.len() >= MOST {
            let unknown = self
                .0
                .iter()
                .enumerate()
                .filter(|(_, v)| v.number.is_none());
            let least = unknown.min_by_key(|(_, v)| v.ms).map(|(i, _)| i);
            if let Some(i) = least {
                self.0.remove(i);
            }
        }
        self.0.push(Voice {
            side,
            number: None,
            sum: vec![],
            ms: 0,
            longest: 0,
            lines: vec![],
        });
        self.0.len() - 1
    }

    /// Makes one voice of two that have become alike.
    fn join(&mut self) -> Vec<(u32, u32)> {
        let mut changed = vec![];
        while let Some((a, b)) = self.alike() {
            let gone = self.0.remove(b);
            let kept = &mut self.0[a];
            for (sum, x) in kept.sum.iter_mut().zip(&gone.sum) {
                *sum += x;
            }
            kept.ms += gone.ms;
            kept.longest = kept.longest.max(gone.longest);
            kept.lines.extend(gone.lines);
            kept.lines.sort_unstable();
            // The number people have seen for longer.
            kept.number = match (kept.number, gone.number) {
                (Some(x), Some(y)) => Some(x.min(y)),
                (x, y) => x.or(y),
            };
            if let Some(number) = kept.number {
                changed.extend(kept.lines.iter().map(|l| (*l, number)));
            }
        }
        changed
    }

    fn alike(&self) -> Option<(usize, usize)> {
        let mut best: Option<(usize, usize, f32)> = None;
        for (a, x) in self.0.iter().enumerate() {
            for (b, y) in self.0.iter().enumerate().skip(a + 1) {
                if x.side != y.side {
                    continue;
                }
                let both = x.number.is_some() && y.number.is_some();
                let margin = self.alike_by(&x.sum, &y.sum) - if both { SAME_VOICES } else { SAME };
                if margin >= 0.0 && best.is_none_or(|(_, _, m)| margin > m) {
                    best = Some((a, b, margin));
                }
            }
        }
        best.map(|(a, b, _)| (a, b))
    }

    /// Numbers voices that were heard well enough.
    fn number(&mut self) -> Vec<(u32, u32)> {
        let mut changed = vec![];
        for i in 0..self.0.len() {
            let v = &self.0[i];
            let clear = v.longest >= SENTENCE_MS || v.ms >= SEVERAL_MS;
            let known = self.0.iter().any(|k| {
                k.number.is_some() && k.side == v.side && self.alike_by(&k.sum, &v.sum) >= NEW
            });
            if v.number.is_some() || !clear || known {
                continue;
            }
            // The lowest one that no line has. One is free again after two
            // voices became one.
            let free = (1..).find(|n| self.0.iter().all(|v| v.number != Some(*n)));
            self.0[i].number = free;
            let number = free.unwrap_or(1);
            changed.extend(self.0[i].lines.iter().map(|l| (*l, number)));
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANN: [f32; 3] = [1.0, 0.05, 0.0];
    const BOB: [f32; 3] = [0.0, 1.0, 0.1];
    const EVE: [f32; 3] = [0.1, 0.0, 1.0];

    /// Adds lines in order and returns the number each one has in the end.
    fn numbers(voices: &mut Voices, said: &[(i64, Option<[f32; 3]>)]) -> Vec<Option<u32>> {
        let mut out = vec![None; said.len()];
        for (line, (ms, print)) in said.iter().enumerate() {
            let said = Said {
                line: line as u32 * 8,
                side: Side::Room,
                ms: *ms,
                goes_on: None,
            };
            for (line, number) in voices.add(&said, print.map(|p| p.to_vec())) {
                out[line as usize / 8] = Some(number);
            }
        }
        out
    }

    #[test]
    fn voices_are_numbered_as_they_appear_and_keep_their_number() {
        let said = [ANN, BOB, ANN, EVE, BOB].map(|v| (3_000, Some(v)));
        assert_eq!(
            numbers(&mut Voices::default(), &said),
            [Some(1), Some(2), Some(1), Some(3), Some(2)]
        );
    }

    #[test]
    fn a_new_voice_needs_a_sentence_or_several_remarks() {
        let mut said = vec![(3_000, Some(ANN))];
        said.extend([(1_500, Some(BOB)); 3]);
        let found = numbers(&mut Voices::default(), &said);
        assert_eq!(found, [Some(1), None, None, None]);
        said.push((1_600, Some(BOB)));
        let found = numbers(&mut Voices::default(), &said);
        assert_eq!(found[1..], [Some(2); 4], "earlier lines are named too");
    }

    #[test]
    fn two_that_become_alike_are_one_again() {
        // Heard badly at first, then more and more like Ann.
        let odd = [0.35, 0.0, 0.94];
        let between = [0.75, 0.0, 0.66];
        let said = [
            (4_000, Some(ANN)),
            (3_000, Some(odd)),
            (3_000, Some(BOB)),
            (8_000, Some(between)),
        ];
        let mut voices = Voices::default();
        let before = numbers(&mut voices, &said[..3]);
        assert_eq!(before, [Some(1), Some(2), Some(3)]);
        let after = numbers(&mut Voices::default(), &said);
        assert_eq!(after, [Some(1), Some(1), Some(3), Some(1)]);
    }

    #[test]
    fn too_little_speech_names_nobody_unless_it_goes_on() {
        let mut voices = Voices::default();
        numbers(&mut voices, &[(3_000, Some(ANN))]);
        let mut said = Said {
            line: 8,
            side: Side::Room,
            ms: 600,
            goes_on: None,
        };
        assert!(voices.add(&said, Some(BOB.to_vec())).is_empty());
        said.goes_on = Some(0);
        assert_eq!(voices.add(&said, None), [(8, 1)]);
    }

    #[test]
    fn nobody_is_on_both_sides_and_your_own_lines_free_their_number() {
        let mut voices = Voices::default();
        numbers(&mut voices, &[(3_000, Some(ANN))]);
        let said = |line| Said {
            line,
            side: Side::Call,
            ms: 3_000,
            goes_on: None,
        };
        assert_eq!(voices.add(&said(8), Some(ANN.to_vec())), [(8, 2)]);
        voices.forget(&[0]);
        assert_eq!(voices.add(&said(16), Some(BOB.to_vec())), [(16, 1)]);
    }

    #[test]
    fn voices_kept_in_mind_are_limited() {
        let mut voices = Voices::default();
        for line in 0..200 {
            let mut print = vec![0.0; 200];
            print[line as usize] = 1.0;
            let said = Said {
                line,
                side: Side::Room,
                ms: 1_500,
                goes_on: None,
            };
            voices.add(&said, Some(print));
        }
        assert!(voices.0.len() <= MOST);
    }
}
