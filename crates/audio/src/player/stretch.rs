//! Speech faster or slower at its own pitch: short windows of the sound are
//! laid over each other, each moved to where it fits the one before it best.
//! Works on 16 kHz mono and holds well under a second.

use zeroize::Zeroize;

/// One window, 30 ms. Half of it is new sound each time.
const WINDOW: usize = 480;
const HOP: usize = WINDOW / 2;
/// How far a window may be moved to fit, 10 ms either way.
const REACH: usize = 160;
/// Enough silence after the last sample for every window over it.
pub(super) const PADDING: usize = WINDOW + 2 * REACH;

pub(super) struct Stretch {
    speed: f64,
    input: Vec<f32>,
    /// The place in the sound of `input[0]`.
    base: usize,
    /// Where the next window would start if nothing had to fit.
    wanted: f64,
    /// Where the window before it started.
    before: Option<usize>,
    /// The second half of that window, which the next one is laid over.
    tail: [f32; HOP],
}

impl Stretch {
    pub fn new(speed: f32) -> Self {
        Self {
            speed: f64::from(speed),
            input: Vec::with_capacity(4 * WINDOW + 2 * REACH),
            base: 0,
            wanted: 0.0,
            before: None,
            tail: [0.0; HOP],
        }
    }

    pub fn push(&mut self, samples: &[i16]) {
        let wide = samples.iter().map(|&s| f32::from(s) / 32_768.0);
        self.input.extend(wide);
    }

    /// Adds the next 15 ms to `out` and returns where in the sound they are
    /// from, or nothing until more sound is pushed.
    pub fn pull(&mut self, out: &mut Vec<i16>) -> Option<usize> {
        let wanted = self.wanted.round() as usize;
        if self.base + self.input.len() < wanted + REACH + WINDOW {
            return None;
        }
        let start = match self.before {
            Some(before) => self.fitting(before + HOP, wanted),
            None => wanted,
        };
        let from = start - self.base;
        for i in 0..HOP {
            let rising = hann(i) * self.input[from + i];
            out.push(((self.tail[i] + rising).clamp(-1.0, 1.0) * 32_767.0) as i16);
            self.tail[i] = hann(i + HOP) * self.input[from + i + HOP];
        }
        self.before = Some(start);
        self.wanted += HOP as f64 * self.speed;
        self.forget((start + HOP).min((self.wanted.round() as usize).saturating_sub(REACH)));
        Some(start)
    }

    /// The start near `wanted` whose sound is most like what would have come
    /// next, at `natural`.
    fn fitting(&self, natural: usize, wanted: usize) -> usize {
        let at = |place: usize| &self.input[place - self.base..place - self.base + HOP];
        let next = at(natural);
        let (mut best, mut best_score) = (wanted, f32::MIN);
        for start in wanted.saturating_sub(REACH).max(self.base)..=wanted + REACH {
            let tried = at(start);
            let alike: f32 = tried.iter().zip(next).map(|(a, b)| a * b).sum();
            let loud: f32 = tried.iter().map(|a| a * a).sum();
            let score = alike / (loud + 1e-6).sqrt();
            if score > best_score {
                (best, best_score) = (start, score);
            }
        }
        best
    }

    /// Wipes and drops the sound before `place`.
    fn forget(&mut self, place: usize) {
        let count = place.saturating_sub(self.base).min(self.input.len());
        self.input[..count].zeroize();
        self.input.drain(..count);
        self.base += count;
    }
}

impl Drop for Stretch {
    fn drop(&mut self) {
        self.input.zeroize();
        self.tail.zeroize();
    }
}

/// Two of these half a window apart add up to one.
fn hann(i: usize) -> f32 {
    0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(samples: usize) -> Vec<i16> {
        (0..samples)
            .map(|i| {
                ((std::f32::consts::TAU * 220.0 * i as f32 / 16_000.0).sin() * 12_000.0) as i16
            })
            .collect()
    }

    fn stretched(speed: f32, sound: &[i16]) -> (Vec<i16>, Vec<usize>) {
        let mut stretch = Stretch::new(speed);
        let (mut out, mut places) = (vec![], vec![]);
        for part in sound.chunks(1_600) {
            stretch.push(part);
            while let Some(place) = stretch.pull(&mut out) {
                places.push(place);
            }
            assert!(stretch.input.len() < 16_000, "holds under a second");
        }
        (out, places)
    }

    fn crossings(sound: &[i16]) -> usize {
        sound.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count()
    }

    #[test]
    fn faster_and_slower_speech_keeps_its_pitch_and_level() {
        let sound = tone(32_000);
        for speed in [0.75, 1.25, 1.5, 2.0] {
            let (out, places) = stretched(speed, &sound);
            let expected = 32_000.0 / speed;
            assert!(
                (out.len() as f32 - expected).abs() < 1_000.0,
                "{speed}: length"
            );
            // 220 times a second, as before, however long it now takes.
            let per_second = crossings(&out) as f32 * 16_000.0 / out.len() as f32;
            assert!((per_second - 220.0).abs() < 4.0, "{speed}: {per_second} Hz");
            let peak = out[2_000..].iter().map(|s| s.abs()).max().unwrap();
            assert!((10_500..13_500).contains(&peak), "{speed}: level {peak}");
            // Each piece is from about where the speed says.
            for (i, &place) in places.iter().enumerate() {
                let wanted = i as f32 * HOP as f32 * speed;
                assert!((place as f32 - wanted).abs() <= REACH as f32 + 1.0);
            }
        }
    }

    #[test]
    fn silence_stays_silent() {
        let (out, _) = stretched(1.5, &vec![0; 8_000]);
        assert!(out.iter().all(|&s| s == 0));
    }
}
