//! Finds where one settled line changes to another voice. People answer each
//! other faster than the pause that ends a line, so in a room, or among the
//! people on the other side, one line may hold several of them.

use crate::reader::{ms_to_samples, samples_to_ms};
use crate::speakers::cosine;
use md_types::{VoiceScale, Word};
use std::ops::Range;

/// Lines leave room for this many numbers, so that their parts stay in order.
pub const MOST: u32 = 8;
/// The line that a part was cut from.
pub fn whole(line: u32) -> u32 {
    line - line % MOST
}

const FRAME_MS: i64 = 20;
/// A pause between two people is at least this long.
const PAUSE_MS: i64 = 140;
/// Pieces shorter than this say little about a voice.
const LEAST_MS: i64 = 1_000;
/// Silence is this far below the louder parts, as a factor of the amplitude.
const SILENCE: f32 = 0.06;
/// Two pieces less alike than this are two people. Computer voices, pieces of
/// one second: the same person 0.36 or more in 95 %, others 0.26 or less.
const APART: f32 = 0.28;

/// Stretches of speech between pauses, each long enough to be compared, in ms.
pub fn pieces(pcm: &[i16]) -> Vec<Range<i64>> {
    let loudness: Vec<f32> = pcm
        .chunks(ms_to_samples(FRAME_MS))
        .map(|f| {
            let power: f32 = f.iter().map(|s| f32::from(*s).powi(2)).sum();
            (power / f.len() as f32).sqrt()
        })
        .collect();
    let mut order = loudness.clone();
    order.sort_by(f32::total_cmp);
    let loud = order.get(order.len() * 9 / 10).copied().unwrap_or(0.0);
    let mut out: Vec<Range<i64>> = vec![];
    for (i, _) in loudness
        .iter()
        .enumerate()
        .filter(|(_, l)| **l > (loud * SILENCE).max(10.0))
    {
        let at = i as i64 * FRAME_MS;
        match out.last_mut() {
            Some(piece) if at - piece.end < PAUSE_MS => piece.end = at + FRAME_MS,
            _ => out.push(at..at + FRAME_MS),
        }
    }
    // A short one belongs to the neighbour it is closer to.
    while out.len() > 1 {
        let Some(i) = out.iter().position(|p| p.end - p.start < LEAST_MS) else {
            break;
        };
        let gap = |a: usize| out[a + 1].start - out[a].end;
        let first = match i {
            0 => 0,
            i if i + 1 == out.len() || gap(i - 1) <= gap(i) => i - 1,
            i => i,
        };
        out[first].end = out[first + 1].end;
        out.remove(first + 1);
    }
    let total = samples_to_ms(pcm.len());
    out.iter_mut().for_each(|p| p.end = p.end.min(total));
    out
}

/// One person's share of a line.
#[derive(Debug, PartialEq)]
pub struct Part {
    pub span: Range<i64>,
    pub speech_ms: i64,
    /// Sum of the voice prints. None if there is too little to tell.
    pub print: Option<Vec<f32>>,
}

/// Joins neighbouring pieces of one voice.
pub fn join(pieces: Vec<(Range<i64>, Option<Vec<f32>>)>, scale: VoiceScale) -> Vec<Part> {
    let mut out: Vec<Part> = vec![];
    for (span, print) in pieces {
        let ms = span.end - span.start;
        let print = print.map(|p| p.iter().map(|x| x * ms as f32).collect::<Vec<_>>());
        let last = out.last_mut().filter(|part| match (&part.print, &print) {
            (Some(a), Some(b)) => scale.apply(cosine(a, b)) >= APART,
            _ => true,
        });
        let Some(part) = last else {
            out.push(Part {
                span,
                speech_ms: ms,
                print,
            });
            continue;
        };
        part.span.end = span.end;
        part.speech_ms += ms;
        match (&mut part.print, print) {
            (Some(sum), Some(more)) => sum.iter_mut().zip(more).for_each(|(s, x)| *s += x),
            (none, more) => *none = none.take().or(more),
        }
    }
    out
}

/// The words of each part. None if they cannot be told apart by their times.
pub fn texts(parts: &[Part], words: &[Word]) -> Option<Vec<String>> {
    let mut out = vec![String::new(); parts.len()];
    for word in words {
        // Some models stretch a word to the next one, so its start counts.
        let at = word.start_ms + (word.end_ms - word.start_ms).clamp(0, 200) / 2;
        let later = parts.windows(2).filter(|p| {
            let middle = (p[0].span.end + p[1].span.start) / 2;
            at >= middle
        });
        out[later.count()].push_str(&word.text);
    }
    let out: Vec<_> = out.into_iter().map(|t| t.trim().to_owned()).collect();
    (out.iter().all(|t| !t.is_empty())).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(parts: &[(i64, i16)]) -> Vec<i16> {
        let mut out = vec![];
        for (ms, level) in parts {
            out.extend(vec![*level; ms_to_samples(*ms)]);
        }
        out
    }

    #[test]
    fn speech_is_divided_at_pauses_into_pieces_long_enough() {
        let pcm = sound(&[(100, 0), (2000, 5000), (200, 20), (1500, 4000), (300, 0)]);
        assert_eq!(pieces(&pcm), [100..2100, 2300..3800]);
        let short = sound(&[(2000, 5000), (400, 0), (500, 5000), (200, 0), (1500, 5000)]);
        assert_eq!(pieces(&short), [0..2000, 2400..4600]);
        assert_eq!(pieces(&sound(&[(500, 5000)])).first(), Some(&(0..500)));
        assert!(pieces(&sound(&[(500, 0)])).is_empty());
    }

    #[test]
    fn neighbouring_pieces_of_one_voice_are_one_part() {
        let (ann, bob) = (Some(vec![1.0, 0.0]), Some(vec![0.0, 1.0]));
        let parts = join(
            vec![
                (0..2000, ann.clone()),
                (2200..4000, Some(vec![0.9, 0.2])),
                (4200..6000, bob.clone()),
                (6200..6700, None),
                (6900..9000, ann),
            ],
            VoiceScale::default(),
        );
        let spans: Vec<_> = parts.iter().map(|p| p.span.clone()).collect();
        assert_eq!(spans, [0..4000, 4200..6700, 6900..9000]);
        assert_eq!(parts[0].speech_ms, 3800);
    }

    #[test]
    fn each_part_gets_its_words() {
        let part = |span| Part {
            span,
            speech_ms: 0,
            print: None,
        };
        let word = |start_ms, end_ms, text: &str| Word {
            start_ms,
            end_ms,
            text: text.into(),
            probability: 1.0,
        };
        let parts = [part(0..1000), part(1200..3000)];
        let words = [
            word(0, 500, " All"),
            word(500, 1150, " good?"),
            word(1150, 2000, " Yes."),
        ];
        let expected = Some(vec!["All good?".into(), "Yes.".into()]);
        assert_eq!(texts(&parts, &words), expected);
        assert_eq!(texts(&parts, &words[..2]), None, "nobody without words");
    }
}
