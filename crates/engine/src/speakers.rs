//! Joins the diarizer's per-stretch speaker numbers into meeting-wide
//! speakers, so someone who returns after an hour keeps their label.

use md_types::{SpeakerTurn, Track, VoiceScale};

/// Minimum mean cosine similarity to treat two voices as one person. Tuned on
/// the default embedding model; see docs/benchmark-results.md.
const SAME_VOICE: f32 = 0.55;
/// Two microphones, or two voices the diarizer already told apart in the same
/// stretch, need stronger evidence.
const SAME_VOICE_STRICT: f32 = 0.72;

/// Echo, noise and people talking at once make pieces of a known voice look
/// like a new one. Measured on calls heard partly through a loudspeaker, such
/// pieces were clear for at most 40 % of their time, and real people for at
/// least 85 %. So a person needs mostly clear speech: one whole sentence, or
/// several short ones.
const CLEAR_SHARE: f32 = 0.5;
const SENTENCE_MS: i64 = 2_500;
const SEVERAL_MS: i64 = 6_000;
/// Someone who says little may be a known voice from further away. This much
/// likeness settles it; different people measured up to 0.3.
const BRIEF_MS: i64 = 8_000;
const BRIEF_SAME_VOICE: f32 = 0.45;

/// Where a voice was heard. The Mac never plays the person who sits at it, so
/// nobody is on both sides, however alike two people sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Room,
    Call,
}

impl Side {
    pub const COUNT: usize = 2;

    pub fn of(track: &Track) -> Self {
        if track.is_computer() {
            Self::Call
        } else {
            Self::Room
        }
    }
}

/// One speaker as the diarizer saw them in one stretch of one track.
#[derive(Debug, Clone)]
pub struct LocalSpeaker {
    pub track: u32,
    pub side: Side,
    pub stretch: u32,
    pub speech_ms: i64,
    /// Length of the excerpts where nobody else speaks, see [`clean_excerpts`].
    pub clear_ms: Vec<i64>,
    /// None when there was too little clean speech to characterise the voice.
    pub embedding: Option<Vec<f32>>,
}

/// Returns a global speaker number per local speaker, or None where the voice
/// could not be identified. Numbers follow order of appearance. `scale` is that
/// of the model the voices were characterised with.
pub fn reconcile(
    locals: &[LocalSpeaker],
    expected: Option<u32>,
    scale: VoiceScale,
) -> Vec<Option<usize>> {
    let mut clusters: Vec<Vec<usize>> = (0..locals.len())
        .filter(|&i| locals[i].embedding.is_some())
        .map(|i| vec![i])
        .collect();
    let compare =
        |a: &Vec<usize>, b: &Vec<usize>| Evidence::new(&locals[a[0]], &locals[b[0]], scale);
    // What is known about each pair of clusters. Kept up to date on merging,
    // so an eight-hour meeting with several microphones stays quick.
    let mut pairs: Vec<Vec<Evidence>> = clusters
        .iter()
        .map(|a| clusters.iter().map(|b| compare(a, b)).collect())
        .collect();

    while let Some((a, b)) = closest(&pairs) {
        let too_many = expected.is_some_and(|n| clusters.len() > n.max(1) as usize);
        let margin = pairs[a][b].margin();
        if margin == NEVER || (margin < 0.0 && !too_many) {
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

    let (mut people, mut others): (Vec<_>, Vec<_>) =
        clusters.into_iter().partition(|c| is_person(c, locals));
    if people.is_empty() {
        // A few short remarks are all there is, so they have to do.
        people = std::mem::take(&mut others);
    }
    join_brief(&mut people, others, locals, scale);

    people.iter_mut().for_each(|c| c.sort_unstable());
    people.sort_by_key(|c| c[0]);
    let mut out = vec![None; locals.len()];
    for (speaker, members) in people.iter().enumerate() {
        for &m in members {
            out[m] = Some(speaker);
        }
    }
    out
}

fn clear_ms(members: &[usize], locals: &[LocalSpeaker]) -> i64 {
    members.iter().flat_map(|&m| &locals[m].clear_ms).sum()
}

/// Whether a voice was heard well enough to say that somebody new is there.
fn is_person(members: &[usize], locals: &[LocalSpeaker]) -> bool {
    let clear = clear_ms(members, locals);
    let whole_sentence = members
        .iter()
        .flat_map(|&m| &locals[m].clear_ms)
        .any(|ms| *ms >= SENTENCE_MS);
    // Excerpts are limited in length, so speech beyond the limit counts only
    // as much.
    let speech: i64 = members
        .iter()
        .map(|&m| locals[m].speech_ms.min(EXCERPTS_MS))
        .sum();
    clear as f32 >= CLEAR_SHARE * speech as f32 && (whole_sentence || clear >= SEVERAL_MS)
}

/// Gives voices heard only briefly, or not clearly, to the person they
/// resemble. Unclear ones that resemble nobody are left without a name.
fn join_brief(
    people: &mut Vec<Vec<usize>>,
    unclear: Vec<Vec<usize>>,
    locals: &[LocalSpeaker],
    scale: VoiceScale,
) {
    let mut order: Vec<Vec<usize>> = std::mem::take(people);
    order.sort_by_key(|c| std::cmp::Reverse(clear_ms(c, locals)));
    let known = order.len();
    for (i, members) in order.into_iter().chain(unclear).enumerate() {
        let brief = i >= known || clear_ms(&members, locals) < BRIEF_MS;
        let nearest = people
            .iter()
            .enumerate()
            .map(|(p, person)| (p, likeness(&members, person, locals, scale)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match nearest {
            Some((p, alike)) if brief && alike >= BRIEF_SAME_VOICE => people[p].extend(members),
            _ if i < known => people.push(members),
            _ => {}
        }
    }
}

fn likeness(a: &[usize], b: &[usize], locals: &[LocalSpeaker], scale: VoiceScale) -> f32 {
    let mut all: Option<Evidence> = None;
    for &x in a {
        for &y in b {
            let evidence = Evidence::new(&locals[x], &locals[y], scale);
            match &mut all {
                Some(sum) => sum.add(evidence),
                None => all = Some(evidence),
            }
        }
    }
    all.filter(|e| !e.apart)
        .map_or(0.0, |e| e.sum / e.weight.max(1.0))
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
    /// On different sides of a call.
    apart: bool,
}

const NEVER: f32 = f32::NEG_INFINITY;

impl Evidence {
    fn new(x: &LocalSpeaker, y: &LocalSpeaker, scale: VoiceScale) -> Self {
        let weight = (x.speech_ms.min(30_000) * y.speech_ms.min(30_000)) as f32;
        Self {
            sum: weight * similarity(x, y, scale),
            weight,
            strict: x.track != y.track || x.stretch == y.stretch,
            apart: x.side != y.side,
        }
    }

    fn add(&mut self, other: Self) {
        self.sum += other.sum;
        self.weight += other.weight;
        self.strict |= other.strict;
        self.apart |= other.apart;
    }

    /// Above zero when they are one person.
    fn margin(&self) -> f32 {
        if self.apart {
            return NEVER;
        }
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

fn similarity(a: &LocalSpeaker, b: &LocalSpeaker, scale: VoiceScale) -> f32 {
    match (&a.embedding, &b.embedding) {
        (Some(a), Some(b)) => scale.apply(cosine(a, b)),
        _ => 0.0,
    }
}

/// The average voice of each meeting-wide speaker, weighted by speech. Empty
/// for those on the other side.
pub fn centroids(locals: &[LocalSpeaker], global: &[Option<usize>], side: Side) -> Vec<Vec<f32>> {
    let count = global.iter().flatten().max().map_or(0, |m| m + 1);
    let mut out: Vec<Vec<f32>> = vec![vec![]; count];
    for (local, speaker) in locals.iter().zip(global).filter(|(l, _)| l.side == side) {
        if let (Some(e), Some(s)) = (&local.embedding, speaker) {
            let weight = local.clear_ms.iter().sum::<i64>() as f32;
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

/// How much of a voice is used to characterise it.
pub const EXCERPTS_MS: i64 = 20_000;

/// The clearest excerpts of one speaker: nobody else talking, edges trimmed,
/// longest first, at most [`EXCERPTS_MS`] in total. Someone who only says short
/// things is characterised by several of them together.
pub fn clean_excerpts(turns: &[SpeakerTurn], speaker: u32) -> Vec<(i64, i64)> {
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
    let mut left = EXCERPTS_MS;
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

    /// With the default model.
    fn reconcile(locals: &[LocalSpeaker], expected: Option<u32>) -> Vec<Option<usize>> {
        super::reconcile(locals, expected, VoiceScale::default())
    }

    #[test]
    fn the_limits_follow_the_model() {
        // cos 53 = 0.6: one person for the default model, and nearly as
        // different as two people get for one whose prints are all more alike.
        let (a, b) = ([1.0, 0.0, 0.0], [0.6, 0.8, 0.0]);
        let locals = [local(0, 0, Some(a)), local(0, 1, Some(b))];
        assert_eq!(reconcile(&locals, None), [Some(0), Some(0)]);
        let other = VoiceScale {
            strangers: 0.5,
            same: 0.7,
        };
        let found = super::reconcile(&locals, None, other);
        assert_eq!(found, [Some(0), Some(1)]);
    }

    fn local(track: u32, stretch: u32, v: Option<[f32; 3]>) -> LocalSpeaker {
        LocalSpeaker {
            track,
            side: Side::Room,
            stretch,
            speech_ms: 10_000,
            clear_ms: vec![5_000, 4_000],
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

    fn heard(speech_ms: i64, clear_ms: &[i64], v: [f32; 3]) -> LocalSpeaker {
        LocalSpeaker {
            speech_ms,
            clear_ms: clear_ms.to_vec(),
            ..local(0, 0, Some(v))
        }
    }

    #[test]
    fn pieces_of_voices_talking_at_once_are_not_people() {
        let locals = [
            heard(90_000, &[9_000, 11_000], ANN),
            heard(80_000, &[9_000, 11_000], BOB),
            // Mostly under other voices, and a little like Ann.
            heard(17_000, &[2_600, 1_000], [0.6, 0.1, 0.79]),
            // One noisy line like nobody.
            heard(2_300, &[1_900], [-1.0, 0.0, 0.1]),
        ];
        assert_eq!(reconcile(&locals, None), [Some(0), Some(1), Some(0), None]);
    }

    #[test]
    fn someone_who_says_one_clear_sentence_is_kept() {
        let locals = [
            heard(90_000, &[20_000], ANN),
            heard(3_700, &[3_400], BOB),
            heard(8_000, &[1_200, 1_300, 1_400, 1_100, 1_200], [0.0, 0.2, 1.0]),
        ];
        assert_eq!(reconcile(&locals, None), [Some(0), Some(1), Some(2)]);
    }

    #[test]
    fn short_remarks_alone_still_have_speakers() {
        let locals = [heard(1_800, &[1_500], ANN), heard(1_900, &[1_600], BOB)];
        assert_eq!(reconcile(&locals, None), [Some(0), Some(1)]);
    }

    #[test]
    fn nobody_is_on_both_sides_of_a_call() {
        let call = |v| LocalSpeaker {
            side: Side::Call,
            ..local(1, 1, Some(v))
        };
        let locals = [local(0, 0, Some(ANN)), call(ANN), call(BOB)];
        for expected in [None, Some(3), Some(1)] {
            let found = reconcile(&locals, expected);
            assert_ne!(found[0], found[1], "{expected:?}");
        }
        // Nor is a short remark given to the voice it resembles over there.
        let brief = LocalSpeaker {
            speech_ms: 1_800,
            clear_ms: vec![1_500],
            ..local(0, 0, Some(ANN))
        };
        assert_ne!(reconcile(&[call(ANN), brief], None)[1], Some(0));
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
            clean_excerpts(&turns, 0),
            vec![(5_150, 9_850), (150, 3_850)]
        );
        let long = [turn(0, 60_000, 0)];
        assert_eq!(clean_excerpts(&long, 0), vec![(150, 20_150)]);
        assert!(clean_excerpts(&turns, 1).is_empty());
        let brief: Vec<_> = (0..3).map(|i| turn(i * 3000, i * 3000 + 900, 0)).collect();
        assert_eq!(clean_excerpts(&brief, 0).len(), 3);
        assert!(clean_excerpts(&brief[..2], 0).is_empty());
    }
}
