//! Chooses speech-recognition windows. Storage blocks are a durability unit;
//! windows follow speech, so words are not cut at block boundaries.

use crate::languages::LanguageRun;
use crate::reader::{ms_to_samples, samples_to_ms};
use md_types::Span;

/// Whisper encodes 30 s at a time; staying below it leaves room for padding.
pub const MAX_WINDOW_MS: i64 = 28_000;
/// Silence longer than this always starts a new window.
const SPLIT_SILENCE_MS: i64 = 2_000;
const PAD_MS: i64 = 200;

/// One stretch of audio for the speech model, in one language.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub span: Span,
    pub language: Option<String>,
}

/// Packs speech into windows no longer than [`MAX_WINDOW_MS`], cutting in
/// silence where possible and otherwise at the quietest moment. A change of
/// language always starts a new window.
pub fn plan(runs: &[LanguageRun], pcm: &[i16]) -> Vec<Window> {
    let mut out = Vec::new();
    for run in runs {
        out.extend(pack(&run.speech, pcm).into_iter().map(|span| Window {
            span,
            language: run.language.clone(),
        }));
    }
    pad(&mut out, samples_to_ms(pcm.len()));
    out
}

fn pack(speech: &[Span], pcm: &[i16]) -> Vec<Span> {
    let max = MAX_WINDOW_MS - 2 * PAD_MS;
    let mut windows: Vec<Span> = Vec::new();
    for span in speech.iter().flat_map(|s| split_long(*s, pcm, max)) {
        match windows.last_mut() {
            Some(w)
                if span.end_ms - w.start_ms <= max
                    && span.start_ms - w.end_ms <= SPLIT_SILENCE_MS =>
            {
                w.end_ms = span.end_ms
            }
            _ => windows.push(span),
        }
    }
    windows
}

/// Pads into silence only, never into a neighbouring window.
fn pad(windows: &mut Vec<Window>, total: i64) {
    let bounds: Vec<Span> = windows.iter().map(|w| w.span).collect();
    for (i, w) in windows.iter_mut().enumerate() {
        let w = &mut w.span;
        let before = if i == 0 {
            0
        } else {
            mid(bounds[i - 1].end_ms, w.start_ms)
        };
        let after = bounds
            .get(i + 1)
            .map_or(total, |n| mid(w.end_ms, n.start_ms));
        w.start_ms = (w.start_ms - PAD_MS).max(before).max(0);
        w.end_ms = (w.end_ms + PAD_MS).min(after).min(total);
    }
    windows.retain(|w| w.span.end_ms > w.span.start_ms);
}

/// Where to end a stretch of audio so the next one starts in silence.
pub fn stretch_end(speech: &[Span], pcm: &[i16]) -> usize {
    let total = samples_to_ms(pcm.len());
    let floor = total / 2;
    let mut cut = None;
    let mut previous = 0;
    for s in speech.iter().chain(std::iter::once(&Span {
        start_ms: total,
        end_ms: total,
    })) {
        if s.start_ms - previous >= 300 && previous >= floor {
            cut = Some(mid(previous, s.start_ms));
        }
        previous = previous.max(s.end_ms);
    }
    ms_to_samples(cut.unwrap_or_else(|| quietest(pcm, floor, total)))
}

fn mid(a: i64, b: i64) -> i64 {
    a + (b - a) / 2
}

fn split_long(span: Span, pcm: &[i16], max: i64) -> Vec<Span> {
    let mut out = Vec::new();
    let mut start = span.start_ms;
    while span.end_ms - start > max {
        let cut = quietest(pcm, start + max * 2 / 3, start + max);
        out.push(Span {
            start_ms: start,
            end_ms: cut,
        });
        start = cut;
    }
    out.push(Span {
        start_ms: start,
        end_ms: span.end_ms,
    });
    out
}

/// Centre of the quietest 100 ms between two times.
fn quietest(pcm: &[i16], from_ms: i64, to_ms: i64) -> i64 {
    const FRAME_MS: i64 = 100;
    let mut best = (f64::MAX, to_ms);
    let mut at = from_ms;
    while at + FRAME_MS <= to_ms {
        let a = ms_to_samples(at).min(pcm.len());
        let b = ms_to_samples(at + FRAME_MS).min(pcm.len());
        let energy: f64 = pcm[a..b].iter().map(|&s| (s as f64).powi(2)).sum();
        if b > a && energy < best.0 {
            best = (energy, at + FRAME_MS / 2);
        }
        at += FRAME_MS / 2;
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(a: i64, b: i64) -> Span {
        Span {
            start_ms: a,
            end_ms: b,
        }
    }

    fn noise(ms: i64) -> Vec<i16> {
        (0..ms_to_samples(ms))
            .map(|i| if i % 2 == 0 { 8000 } else { -8000 })
            .collect()
    }

    fn spans(speech: &[Span], pcm: &[i16]) -> Vec<Span> {
        let run = LanguageRun {
            language: None,
            speech: speech.to_vec(),
        };
        plan(&[run], pcm).into_iter().map(|w| w.span).collect()
    }

    #[test]
    fn packs_nearby_speech_and_skips_long_silence() {
        let pcm = noise(60_000);
        let w = spans(
            &[span(1000, 5000), span(5600, 9000), span(30_000, 31_000)],
            &pcm,
        );
        assert_eq!(w, vec![span(800, 9200), span(29_800, 31_200)]);
    }

    #[test]
    fn long_speech_is_cut_at_the_quietest_moment_without_loss() {
        let mut pcm = noise(70_000);
        for s in &mut pcm[ms_to_samples(24_000)..ms_to_samples(24_200)] {
            *s = 0;
        }
        let w = spans(&[span(0, 70_000)], &pcm);
        assert!((w[0].end_ms - 24_100).abs() <= 60, "{w:?}");
        assert!(w.windows(2).all(|p| p[0].end_ms == p[1].start_ms));
        assert_eq!((w[0].start_ms, w.last().unwrap().end_ms), (0, 70_000));
        assert!(w.iter().all(|s| s.end_ms - s.start_ms <= MAX_WINDOW_MS));
    }

    #[test]
    fn stretch_ends_in_the_last_silence() {
        let pcm = noise(100_000);
        let end = stretch_end(
            &[span(0, 60_000), span(61_000, 90_000), span(91_000, 100_000)],
            &pcm,
        );
        assert_eq!(samples_to_ms(end), 90_500);
    }
}
