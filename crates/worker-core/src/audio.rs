//! Sample conversion with a bounded gain for quiet recordings.

use md_types::SAMPLE_RATE;
use zeroize::Zeroizing;

/// Speech level that needs no help, about -22 dBFS.
const TARGET_RMS: f32 = 0.08;
/// 20 dB. More would mostly lift room noise.
const MAX_GAIN: f32 = 10.0;
const PEAK_LIMIT: f32 = 0.95;
/// About -60 dBFS: digital silence or an idle converter, left alone.
const SILENCE_RMS: f32 = 0.001;
const FRAME: usize = SAMPLE_RATE as usize / 50;

/// Converts to floats in -1..1. Quiet speech is raised towards one level; the
/// gain never lowers a signal and never pushes a sample past the limit.
pub fn normalised(pcm: &[i16]) -> Zeroizing<Vec<f32>> {
    let gain = gain_for(pcm);
    let mut samples = Zeroizing::new(Vec::with_capacity(pcm.len()));
    samples.extend(pcm.iter().map(|&s| f32::from(s) / 32768.0 * gain));
    samples
}

/// What [`normalised`] multiplies this sound with.
pub fn gain_for(pcm: &[i16]) -> f32 {
    let loud = speech_rms(pcm);
    if loud < SILENCE_RMS {
        return 1.0;
    }
    let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0) as f32 / 32768.0;
    (TARGET_RMS / loud)
        .min(MAX_GAIN)
        .min(PEAK_LIMIT / peak)
        .max(1.0)
}

/// Level of the louder frames, so pauses do not count as quiet speech.
fn speech_rms(pcm: &[i16]) -> f32 {
    let mut frames: Vec<f32> = pcm.chunks(FRAME).map(rms).collect();
    if frames.is_empty() {
        return 0.0;
    }
    let index = (frames.len() - 1) * 9 / 10;
    *frames.select_nth_unstable_by(index, f32::total_cmp).1
}

pub fn rms(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&s| f64::from(s).powi(2)).sum();
    ((sum / samples.len() as f64).sqrt() / 32768.0) as f32
}

/// True when nothing between the two times is above an idle converter's noise.
/// An empty range is unknown, not silent.
pub fn is_silent(pcm: &[i16], start_ms: i64, end_ms: i64) -> bool {
    let index = |ms: i64| ((ms.max(0) as usize) * SAMPLE_RATE as usize / 1000).min(pcm.len());
    let (start, end) = (index(start_ms), index(end_ms));
    start < end
        && pcm[start..end]
            .chunks(FRAME)
            .all(|frame| rms(frame) < SILENCE_RMS)
}

/// Stretches of at least 200 ms between two times that are 20 dB below the
/// speech around them.
pub fn pauses(samples: &[f32], start_ms: i64, end_ms: i64) -> Vec<(i64, i64)> {
    const MIN_FRAMES: usize = 10;
    const FRAME_MS: i64 = 20;
    let at = |ms: i64| (ms.max(0) as usize * SAMPLE_RATE as usize / 1000).min(samples.len());
    let levels: Vec<f32> = samples[at(start_ms)..at(end_ms).max(at(start_ms))]
        .chunks(FRAME)
        .map(|f| (f.iter().map(|s| s * s).sum::<f32>() / f.len() as f32).sqrt())
        .collect();
    let mut sorted = levels.clone();
    sorted.sort_unstable_by(f32::total_cmp);
    let Some(loud) = sorted.get(sorted.len() * 9 / 10) else {
        return vec![];
    };
    let mut found = Vec::new();
    let mut from = 0;
    for quiet in levels.chunk_by(|a, b| (*a < loud / 10.0) == (*b < loud / 10.0)) {
        if quiet[0] < loud / 10.0 && quiet.len() >= MIN_FRAMES {
            let time = |frame: usize| start_ms + frame as i64 * FRAME_MS;
            found.push((time(from), time(from + quiet.len())));
        }
        from += quiet.len();
    }
    found
}

/// The middle of the quietest 200 ms between two positions, for a cut that is
/// unlikely to fall inside a word.
pub fn quietest(pcm: &[i16], from: usize, to: usize) -> usize {
    let span = 10 * FRAME;
    (from..to.saturating_sub(span))
        .step_by(FRAME)
        .min_by(|a, b| rms(&pcm[*a..*a + span]).total_cmp(&rms(&pcm[*b..*b + span])))
        .map_or((from + to) / 2, |start| start + span / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amplitude: f32, len: usize) -> Vec<i16> {
        (0..len)
            .map(|i| ((i as f32 * 0.2).sin() * amplitude * 32767.0) as i16)
            .collect()
    }

    #[test]
    fn quiet_speech_is_raised_within_limits() {
        let quiet = normalised(&tone(0.02, 16_000));
        let peak = quiet.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!((0.1..0.12).contains(&peak), "{peak}");
        let faint = normalised(&tone(0.004, 16_000));
        let peak = faint.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak <= 0.0405, "gain is capped: {peak}");
    }

    #[test]
    fn a_loud_click_prevents_clipping() {
        let mut pcm = tone(0.02, 16_000);
        pcm[8000] = i16::MIN;
        assert!(normalised(&pcm).iter().all(|s| s.abs() <= 1.0));
        assert_eq!(gain_for(&pcm), 1.0);
    }

    #[test]
    fn finds_pauses_relative_to_the_speech() {
        let mut samples = normalised(&tone(0.3, 48_000));
        samples[16_000..24_000].iter_mut().for_each(|s| *s *= 0.02);
        samples[30_000..31_000].fill(0.0);
        assert_eq!(
            pauses(&samples, 0, 3000),
            [(1000, 1500)],
            "62 ms is not a pause"
        );
        assert_eq!(pauses(&samples, 500, 2000), [(1000, 1500)]);
        assert_eq!(pauses(&samples, 5000, 6000), []);
    }

    #[test]
    fn cuts_fall_in_pauses() {
        let mut pcm = tone(0.3, 48_000);
        pcm[25_000..30_000].fill(0);
        assert!((25_000..30_000).contains(&quietest(&pcm, 16_000, 32_000)));
        assert_eq!(quietest(&pcm, 100, 200), 150);
    }

    #[test]
    fn silence_and_loud_audio_are_unchanged() {
        assert_eq!(gain_for(&[3; 16_000]), 1.0);
        assert_eq!(gain_for(&tone(0.9, 16_000)), 1.0);
        assert_eq!(gain_for(&[]), 1.0);
        assert!(is_silent(&[0; 16_000], 0, 1000));
        assert!(!is_silent(&tone(0.1, 16_000), 200, 400));
    }
}
