//! Level measurement for one track.

use md_types::SAMPLE_RATE;

pub const FLOOR_DB: f32 = -90.0;
/// At or above this a converter has run out of range.
const CLIP: f32 = 0.99;
const CLIP_HOLD_FRAMES: u64 = SAMPLE_RATE as u64;
/// Below the noise of a working microphone in a quiet room, in most cases.
const SILENT_DB: f32 = -60.0;
const SILENT_AFTER_FRAMES: u64 = 3 * SAMPLE_RATE as u64;
/// Noise-gated and Bluetooth microphones send exact zeros between words, so
/// only a long run means a muted, denied or stale microphone.
const DIGITAL_SILENCE_FRAMES: u64 = 5 * SAMPLE_RATE as u64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub rms_db: f32,
    pub peak_db: f32,
    pub clipping: bool,
    pub silent: bool,
    /// A long run of exact zeros: no signal is reaching the application.
    pub digital_silence: bool,
}

impl Level {
    pub const FLOOR: Self = Self {
        rms_db: FLOOR_DB,
        peak_db: FLOOR_DB,
        clipping: false,
        silent: true,
        digital_silence: false,
    };
}

pub fn to_db(linear: f64) -> f32 {
    if linear <= 0.0 {
        return FLOOR_DB;
    }
    (20.0 * linear.log10()).max(f64::from(FLOOR_DB)) as f32
}

#[derive(Default, Clone, Copy)]
struct Window {
    sum: f64,
    peak: f32,
    frames: u64,
}

/// Measures over the last two chunks (about 100 ms), so a reader polling ten
/// times a second sees every peak.
#[derive(Default)]
pub struct LevelMeter {
    previous: Window,
    clip_hold: u64,
    quiet_frames: u64,
    zero_frames: u64,
}

impl LevelMeter {
    /// `raw_peak` is the peak before channels were averaged: one clipped
    /// channel is clipping even when the average is not.
    pub fn push(&mut self, samples: &[f32], raw_peak: f32) -> Level {
        let mut now = Window::default();
        for &s in samples {
            let s = if s.is_finite() { s } else { 0.0 };
            now.sum += f64::from(s) * f64::from(s);
            now.peak = now.peak.max(s.abs());
            now.frames += 1;
        }
        let run = |held: bool, count: u64| if held { count + now.frames } else { 0 };

        self.clip_hold = if raw_peak >= CLIP {
            CLIP_HOLD_FRAMES
        } else {
            self.clip_hold.saturating_sub(now.frames)
        };
        self.zero_frames = run(raw_peak == 0.0, self.zero_frames);

        let frames = (now.frames + self.previous.frames).max(1) as f64;
        let rms_db = to_db(((now.sum + self.previous.sum) / frames).sqrt());
        let peak_db = to_db(f64::from(now.peak.max(self.previous.peak)));
        self.quiet_frames = run(rms_db < SILENT_DB, self.quiet_frames);
        self.previous = now;

        Level {
            rms_db,
            peak_db,
            clipping: self.clip_hold > 0,
            silent: self.quiet_frames >= SILENT_AFTER_FRAMES,
            digital_silence: self.zero_frames >= DIGITAL_SILENCE_FRAMES,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHUNK: usize = 800;

    fn sine(amplitude: f32, hz: f32) -> Vec<f32> {
        (0..CHUNK)
            .map(|i| amplitude * (std::f32::consts::TAU * hz * i as f32 / 16_000.0).sin())
            .collect()
    }

    fn push(meter: &mut LevelMeter, samples: &[f32]) -> Level {
        let peak = samples.iter().fold(0f32, |p, s| p.max(s.abs()));
        meter.push(samples, peak)
    }

    #[test]
    fn a_sine_measures_three_db_below_its_peak() {
        let mut meter = LevelMeter::default();
        push(&mut meter, &sine(0.5, 400.0));
        let level = push(&mut meter, &sine(0.5, 400.0));
        assert!((level.peak_db - -6.02).abs() < 0.05, "{level:?}");
        assert!((level.rms_db - -9.03).abs() < 0.05, "{level:?}");
        assert!(!level.clipping && !level.silent && !level.digital_silence);
    }

    #[test]
    fn clipping_holds_for_a_second() {
        let mut meter = LevelMeter::default();
        assert!(push(&mut meter, &[1.0; CHUNK]).clipping);
        for _ in 0..19 {
            assert!(push(&mut meter, &sine(0.1, 400.0)).clipping);
        }
        assert!(!push(&mut meter, &sine(0.1, 400.0)).clipping);
    }

    #[test]
    fn quiet_is_not_digital_silence() {
        let mut meter = LevelMeter::default();
        assert!(!push(&mut meter, &sine(0.0005, 400.0)).silent);
        let level = (0..110)
            .map(|_| push(&mut meter, &sine(0.0005, 400.0)))
            .last()
            .unwrap();
        assert!(level.silent && !level.digital_silence);
        let level = (0..110)
            .map(|_| push(&mut meter, &[0.0; CHUNK]))
            .last()
            .unwrap();
        assert!(level.silent && level.digital_silence);
        assert_eq!(level.rms_db, FLOOR_DB);
        // Speech clears both once the quiet chunk has left the window.
        push(&mut meter, &sine(0.3, 400.0));
        let level = push(&mut meter, &sine(0.3, 400.0));
        assert!(!level.silent && !level.digital_silence);
    }
}
