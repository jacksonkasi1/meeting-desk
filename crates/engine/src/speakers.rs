//! Joins the diarizer's per-stretch speaker numbers into meeting-wide
//! speakers, so someone who returns after an hour keeps their label.

use md_types::SpeakerTurn;

/// Minimum mean cosine similarity to treat two voices as one person. Tuned on
/// the default embedding model; see docs/benchmark-results.md.
const SAME_VOICE: f32 = 0.55;
/// Two microphones, or two voices the diarizer already told apart in the same
/// stretch, need stronger evidence.
const SAME_VOICE_STRICT: f32 = 0.72;

/// One speaker as the diarizer saw them in one stretch of one track.
#[derive(Debug, Clone)]
pub struct LocalSpeaker {
    pub track: u32,
    pub stretch: u32,
    pub speech_ms: i64,
    /// None when there was too little clean speech to characterise the voice.
    pub embedding: Option<Vec<f32>>,
}

/// Returns a global speaker number per local speaker, or None where the voice
/// could not be identified. Numbers follow order of appearance.
pub fn reconcile(locals: &[LocalSpeaker], expected: Option<u32>) -> Vec<Option<usize>> {
    let mut clusters: Vec<Vec<usize>> = (0..locals.len())
        .filter(|&i| locals[i].embedding.is_some())
        .map(|i| vec![i])
        .collect();
    let compare = |a: &Vec<usize>, b: &Vec<usize>| Evidence::new(&locals[a[0]], &locals[b[0]]);
    // What is known about each pair of clusters. Kept up to date on merging,
    // so an eight-hour meeting with several microphones stays quick.
    let mut pairs: Vec<Vec<Evidence>> = clusters
        .iter()
        .map(|a| clusters.iter().map(|b| compare(a, b)).collect())
        .collect();

    while let Some((a, b)) = closest(&pairs) {
        let too_many = expected.is_some_and(|n| clusters.len() > n.max(1) as usize);
        if pairs[a][b].margin() < 0.0 && !too_many {
            break;
        }
        let merged = clusters.swap_remove(b);
        clusters[a].extend(merged);
        let gone = pairs.swap_remove(b);
        for (row, extra) in pairs.iter_mut().zip(swapped(gone, b)) {
            row.swap_remove(b);
            row[a].add(extra);
        }
        pairs[a] = pairs.iter().map(|row| row[a]).collect();
    }

    clusters.iter_mut().for_each(|c| c.sort_unstable());
    clusters.sort_by_key(|c| c[0]);
    let mut out = vec![None; locals.len()];
    for (speaker, members) in clusters.iter().enumerate() {
        for &m in members {
            out[m] = Some(speaker);
        }
    }
    out
}

fn swapped(mut row: Vec<Evidence>, i: usize) -> Vec<Evidence> {
    row.swap_remove(i);
    row
}

/// How alike two groups of voices are.
#[derive(Clone, Copy)]
struct Evidence {
    sum: f32,
    weight: f32,
    strict: bool,
}

impl Evidence {
    fn new(x: &LocalSpeaker, y: &LocalSpeaker) -> Self {
        let weight = (x.speech_ms.min(30_000) * y.speech_ms.min(30_000)) as f32;
        Self {
            sum: weight * similarity(x, y),
            weight,
            strict: x.track != y.track || x.stretch == y.stretch,
        }
    }

    fn add(&mut self, other: Self) {
        self.sum += other.sum;
        self.weight += other.weight;
        self.strict |= other.strict;
    }

    /// Above zero when they are one person.
    fn margin(&self) -> f32 {
        let needed = if self.strict {
            SAME_VOICE_STRICT
        } else {
            SAME_VOICE
        };
        self.sum / self.weight.max(1.0) - needed
    }
}

/// The pair with the most evidence for being one person (a < b).
fn closest(pairs: &[Vec<Evidence>]) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize, f32)> = None;
    for (a, row) in pairs.iter().enumerate() {
        for (b, evidence) in row.iter().enumerate().skip(a + 1) {
            let margin = evidence.margin();
            if best.is_none_or(|(_, _, m)| margin > m) {
                best = Some((a, b, margin));
            }
        }
    }
    best.map(|(a, b, _)| (a, b))
}

fn similarity(a: &LocalSpeaker, b: &LocalSpeaker) -> f32 {
    match (&a.embedding, &b.embedding) {
        (Some(a), Some(b)) => cosine(a, b),
        _ => 0.0,
    }
}

/// The average voice of each meeting-wide speaker, weighted by speech.
pub fn centroids(locals: &[LocalSpeaker], global: &[Option<usize>]) -> Vec<Vec<f32>> {
    let count = global.iter().flatten().max().map_or(0, |m| m + 1);
    let mut out: Vec<Vec<f32>> = vec![vec![]; count];
    for (local, speaker) in locals.iter().zip(global) {
        if let (Some(e), Some(s)) = (&local.embedding, speaker) {
            let weight = local.speech_ms.min(30_000) as f32;
            out[*s].resize(e.len(), 0.0);
            out[*s]
                .iter_mut()
                .zip(e)
                .for_each(|(sum, x)| *sum += x * weight);
        }
    }
    out
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norm = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    dot / (norm(a) * norm(b)).max(f32::EPSILON)
}

/// The clearest excerpts of one speaker: nobody else talking, edges trimmed,
/// longest first, at most `limit_ms` in total. Someone who only says short
/// things is characterised by several of them together.
pub fn clean_excerpts(turns: &[SpeakerTurn], speaker: u32, limit_ms: i64) -> Vec<(i64, i64)> {
    const EDGE_MS: i64 = 150;
    const GOOD_MS: i64 = 1_000;
    const SHORT_MS: i64 = 400;
    const ENOUGH_MS: i64 = 1_500;
    let mut spans: Vec<(i64, i64)> = turns
        .iter()
        .filter(|t| t.speaker == speaker)
        .map(|t| (t.start_ms, t.end_ms))
        .collect();
    for other in turns.iter().filter(|t| t.speaker != speaker) {
        spans = spans
            .into_iter()
            .flat_map(|(a, b)| [(a, b.min(other.start_ms)), (a.max(other.end_ms), b)])
            .filter(|(a, b)| b > a)
            .collect();
        spans.dedup();
    }
    let mut spans: Vec<_> = spans
        .into_iter()
        .map(|(a, b)| (a + EDGE_MS, b - EDGE_MS))
        .filter(|(a, b)| b - a >= SHORT_MS)
        .collect();
    if spans.iter().any(|(a, b)| b - a >= GOOD_MS) {
        spans.retain(|(a, b)| b - a >= GOOD_MS);
    } else if spans.iter().map(|(a, b)| b - a).sum::<i64>() < ENOUGH_MS {
        return vec![];
    }
    spans.sort_by_key(|(a, b)| a - b);
    let mut left = limit_ms;
    let mut out = Vec::new();
    for (a, b) in spans {
        if left < SHORT_MS {
            break;
        }
        let b = b.min(a + left);
        left -= b - a;
        out.push((a, b));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(track: u32, stretch: u32, v: Option<[f32; 3]>) -> LocalSpeaker {
        LocalSpeaker {
            track,
            stretch,
            speech_ms: 10_000,
            embedding: v.map(|v| v.to_vec()),
        }
    }

    const ANN: [f32; 3] = [1.0, 0.05, 0.0];
    const BOB: [f32; 3] = [0.0, 1.0, 0.1];

    #[test]
    fn returning_speaker_keeps_the_label() {
        let locals = [
            local(0, 0, Some(ANN)),
            local(0, 0, Some(BOB)),
            local(0, 1, Some(BOB)),
            local(0, 9, Some([0.95, 0.2, 0.1])),
        ];
        assert_eq!(
            reconcile(&locals, None),
            vec![Some(0), Some(1), Some(1), Some(0)]
        );
    }

    #[test]
    fn moderately_similar_voices_in_one_stretch_stay_apart() {
        let a = [1.0, 0.0, 0.0];
        let b = [0.65, 0.76, 0.0];
        assert_eq!(
            reconcile(&[local(0, 0, Some(a)), local(0, 0, Some(b))], None),
            [Some(0), Some(1)]
        );
        assert_eq!(
            reconcile(&[local(0, 0, Some(a)), local(0, 1, Some(b))], None),
            [Some(0), Some(0)]
        );
    }

    #[test]
    fn unknown_voice_is_not_guessed() {
        let locals = [local(0, 0, Some(ANN)), local(0, 1, None)];
        assert_eq!(reconcile(&locals, None), vec![Some(0), None]);
    }

    #[test]
    fn expected_count_is_an_upper_bound() {
        let locals = [local(0, 0, Some(ANN)), local(0, 1, Some(BOB))];
        assert_eq!(reconcile(&locals, Some(1)), vec![Some(0), Some(0)]);
        assert_eq!(reconcile(&locals, Some(5)), vec![Some(0), Some(1)]);
    }

    #[test]
    fn excerpts_avoid_other_voices() {
        let turn = |s, e, speaker| SpeakerTurn {
            start_ms: s,
            end_ms: e,
            speaker,
        };
        let turns = [
            turn(0, 10_000, 0),
            turn(4_000, 5_000, 1),
            turn(12_000, 12_900, 0),
        ];
        assert_eq!(
            clean_excerpts(&turns, 0, 20_000),
            vec![(5_150, 9_850), (150, 3_850)]
        );
        assert_eq!(clean_excerpts(&turns, 0, 5_000), vec![(5_150, 9_850)]);
        assert!(clean_excerpts(&turns, 1, 20_000).is_empty());
        let brief: Vec<_> = (0..3).map(|i| turn(i * 3000, i * 3000 + 900, 0)).collect();
        assert_eq!(clean_excerpts(&brief, 0, 20_000).len(), 3);
        assert!(clean_excerpts(&brief[..2], 0, 20_000).is_empty());
    }
}
