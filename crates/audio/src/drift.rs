//! Places one device's samples on the host clock.
//!
//! A chunk's arrival time is its capture time plus a delay that is never
//! negative but often late: buffers, scheduling, a busy machine. The least
//! delayed chunks therefore trace the device clock. Each ten-second window
//! keeps its minimum delay; the median slope between those minima is the
//! drift, and the mapping is steered towards the fitted line slowly enough
//! that time never steps while audio is continuous.
//!
//! When every chunk stays late by more than [`GAP_US`] for a second, samples
//! are missing rather than delayed, and a discontinuity is reported at the
//! sample where the delay settled.

use std::collections::VecDeque;

use crate::pcm::{frames_to_us, us_to_frames};

/// A lasting delay beyond this is missing audio. Smaller losses are absorbed
/// by the slow correction.
pub const GAP_US: i64 = 100_000;
const CONFIRM_FRAMES: i64 = 16_000;
/// A delay still shrinking after this long is accepted as it stands.
const CONFIRM_LIMIT_FRAMES: i64 = 4 * 16_000;
/// The first seconds follow the minimum directly: start-up chunks arrive late.
const SETTLE_FRAMES: i64 = 2 * 16_000;
const WINDOW_FRAMES: i64 = 10 * 16_000;
/// Twenty minutes, so the estimate follows a device warming up.
const MAX_POINTS: usize = 120;
const MIN_POINTS: usize = 6;
/// Worse than any working audio clock.
const MAX_SLOPE: f64 = 1_000e-6;
/// Fastest steering on top of the slope: 5 ms over one window.
const MAX_STEER: f64 = 500e-6;

/// Audio went missing just before sample `at`; later samples are `shift_us`
/// later than they had been mapped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Discontinuity {
    pub at: i64,
    pub shift_us: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct Observation {
    pub first: i64,
    pub start_host_us: i64,
    pub end_host_us: i64,
    /// This audio is late and may turn out to follow a gap.
    pub suspect: bool,
    pub discontinuity: Option<Discontinuity>,
}

struct Suspect {
    since: i64,
    /// First sample of the chunk where the delay last shrank.
    at: i64,
    least: f64,
}

struct Point {
    segment: u32,
    x: f64,
    delay: f64,
}

pub struct DriftEstimator {
    frames: i64,
    segment: u32,
    segment_start: i64,
    /// Delay line: `anchor_delay + slope * (x - anchor_x)`.
    anchor_x: f64,
    anchor_delay: f64,
    slope: f64,
    started: bool,
    window_start: i64,
    window_min: Option<(f64, f64)>,
    points: VecDeque<Point>,
    fitted: Option<f64>,
    suspect: Option<Suspect>,
}

impl Default for DriftEstimator {
    fn default() -> Self {
        Self {
            frames: 0,
            segment: 0,
            segment_start: 0,
            anchor_x: 0.0,
            anchor_delay: 0.0,
            slope: 0.0,
            started: false,
            window_start: 0,
            window_min: None,
            points: VecDeque::with_capacity(MAX_POINTS + 1),
            fitted: None,
            suspect: None,
        }
    }
}

impl DriftEstimator {
    /// Device clock error in parts per million; positive when the device runs
    /// fast. None until about a minute of audio has been measured.
    pub fn drift_ppm(&self) -> Option<f32> {
        // A fast device's samples arrive ever earlier than nominal.
        self.fitted.map(|slope| (-slope * 1e6) as f32)
    }

    /// The device was reopened. The index skips ahead so that no reader can
    /// mistake the new stream's audio for a continuation.
    pub fn new_stream(&mut self) {
        self.frames += WINDOW_FRAMES;
        self.started = false;
        self.suspect = None;
    }

    pub fn observe(&mut self, frames: usize, arrival_us: i64) -> Observation {
        let first = self.frames;
        self.frames += frames as i64;
        let end = self.frames;
        let x = nominal(end);
        let delay = arrival_us as f64 - x;

        if !self.started {
            self.started = true;
            self.begin_segment(first, x, delay);
        }

        let mut discontinuity = None;
        let excess = delay - self.delay_at(x);
        if excess < -(GAP_US as f64) {
            // Far too early: the line itself was wrong. Start again from here.
            self.begin_segment(first, x, delay);
        } else if excess < 0.0 && end - self.segment_start <= SETTLE_FRAMES {
            self.anchor(x, delay);
        }

        if excess > GAP_US as f64 {
            discontinuity = self.suspect(first, end, excess);
            if let Some(found) = discontinuity {
                let delay = self.delay_at(x) + found.shift_us as f64;
                self.begin_segment(found.at, x, delay);
            }
        } else {
            self.suspect = None;
            if self.window_min.is_none_or(|(_, least)| delay < least) {
                self.window_min = Some((x, delay));
            }
            if end - self.window_start >= WINDOW_FRAMES {
                self.close_window(x);
                self.window_start = end;
            }
        }

        Observation {
            first,
            start_host_us: self.host_us(first),
            end_host_us: self.host_us(end),
            suspect: self.suspect.is_some(),
            discontinuity,
        }
    }

    fn suspect(&mut self, first: i64, end: i64, excess: f64) -> Option<Discontinuity> {
        /// Improvement that means a backlog is still draining.
        const SHRINK_US: f64 = 20_000.0;
        let suspect = self.suspect.get_or_insert(Suspect {
            since: first,
            at: first,
            least: excess,
        });
        if excess < suspect.least - SHRINK_US {
            suspect.at = first;
        }
        suspect.least = suspect.least.min(excess);
        let settled = end - suspect.at >= CONFIRM_FRAMES;
        if !settled && end - suspect.since < CONFIRM_LIMIT_FRAMES {
            return None;
        }
        let found = Discontinuity {
            at: suspect.at,
            shift_us: suspect.least as i64,
        };
        self.suspect = None;
        Some(found)
    }

    fn begin_segment(&mut self, start: i64, x: f64, delay: f64) {
        self.segment += 1;
        self.segment_start = start;
        self.window_start = start;
        self.window_min = None;
        self.slope = self.fitted.unwrap_or(0.0);
        self.anchor(x, delay);
    }

    fn anchor(&mut self, x: f64, delay: f64) {
        self.anchor_x = x;
        self.anchor_delay = delay;
    }

    fn delay_at(&self, x: f64) -> f64 {
        self.anchor_delay + self.slope * (x - self.anchor_x)
    }

    fn host_us(&self, index: i64) -> i64 {
        let x = nominal(index);
        (x + self.delay_at(x)).round() as i64
    }

    fn close_window(&mut self, x: f64) {
        let Some((min_x, delay)) = self.window_min.take() else {
            return;
        };
        self.points.push_back(Point {
            segment: self.segment,
            x: min_x,
            delay,
        });
        if self.points.len() > MAX_POINTS {
            self.points.pop_front();
        }
        self.fitted = self.fit_slope().or(self.fitted);
        let slope = self.fitted.unwrap_or(0.0);
        let mut offsets: Vec<f64> = self
            .points
            .iter()
            .filter(|p| p.segment == self.segment)
            .map(|p| p.delay - slope * p.x)
            .collect();
        let Some(offset) = median(&mut offsets) else {
            return;
        };

        // Reach the fitted line over the next window, within the speed limit.
        let current = self.delay_at(x);
        let error = offset + slope * x - current;
        self.anchor(x, current);
        let steer = (error / nominal(WINDOW_FRAMES)).clamp(-MAX_STEER, MAX_STEER);
        self.slope = slope + steer;
    }

    /// Theil-Sen: the median of pairwise slopes ignores occasional windows in
    /// which every chunk was late. Pairs never span a gap.
    fn fit_slope(&self) -> Option<f64> {
        if self.points.len() < MIN_POINTS {
            return None;
        }
        // Neighbouring windows say little about slope and much about jitter.
        let far_enough = nominal(WINDOW_FRAMES) * (self.points.len() as f64 / 3.0).max(3.0);
        let mut slopes = Vec::new();
        for (i, a) in self.points.iter().enumerate() {
            for b in self.points.iter().skip(i + 1) {
                if a.segment == b.segment && b.x - a.x >= far_enough {
                    slopes.push((b.delay - a.delay) / (b.x - a.x));
                }
            }
        }
        median(&mut slopes).map(|s| s.clamp(-MAX_SLOPE, MAX_SLOPE))
    }
}

fn nominal(frames: i64) -> f64 {
    frames as f64 * 62.5
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let middle = values.len() / 2;
    Some(*values.select_nth_unstable_by(middle, f64::total_cmp).1)
}

/// Sample offset of `host_us` inside an observed chunk.
pub fn frame_at(observation: &Observation, frames: usize, host_us: i64) -> usize {
    let span = observation.end_host_us - observation.start_host_us;
    if span <= 0 {
        return 0;
    }
    let into = (host_us - observation.start_host_us).clamp(0, span);
    let nominal_span = frames_to_us(frames as i64);
    // Scaled, so the end of the chunk is exactly its last frame.
    (us_to_frames(into * nominal_span / span + 31) as usize).min(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHUNK: i64 = 800;

    /// Deterministic noise in 0..1.
    pub struct Noise(u64);
    impl Noise {
        fn next(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (self.0 >> 33) as f64 / (1u64 << 31) as f64
        }
    }

    /// Feeds `seconds` from a device running `ppm` fast; returns the worst
    /// error of the mapping after `settle` seconds.
    fn run(e: &mut DriftEstimator, ppm: f64, seconds: i64, settle: i64, jitter_us: f64) -> f64 {
        let mut noise = Noise(7);
        let mut worst = 0f64;
        for i in 1..=seconds * 20 {
            let truth = (i * CHUNK) as f64 * 62.5 / (1.0 + ppm * 1e-6);
            // Mostly small delays with occasional long ones.
            let late = if noise.next() < 0.02 {
                60_000.0
            } else {
                jitter_us
            };
            let seen = e.observe(
                CHUNK as usize,
                (truth + 5_000.0 + noise.next() * late) as i64,
            );
            assert!(seen.discontinuity.is_none(), "false gap at chunk {i}");
            if i > settle * 20 {
                worst = worst.max((seen.end_host_us as f64 - truth - 5_000.0).abs());
            }
        }
        worst
    }

    #[test]
    fn drift_is_measured_and_followed_for_hours() {
        for ppm in [-180.0, 0.0, 45.0, 300.0] {
            let mut e = DriftEstimator::default();
            let worst = run(&mut e, ppm, 2 * 3_600, 120, 15_000.0);
            let measured = f64::from(e.drift_ppm().unwrap());
            assert!((measured - ppm).abs() < 5.0, "{ppm} measured as {measured}");
            assert!(worst < 6_000.0, "{ppm} ppm mapped {worst} us off");
        }
    }

    #[test]
    fn no_estimate_from_too_little_audio() {
        let mut e = DriftEstimator::default();
        run(&mut e, 0.0, 30, 5, 5_000.0);
        assert_eq!(e.drift_ppm(), None);
    }

    #[test]
    fn a_stall_that_catches_up_is_not_a_gap() {
        let mut e = DriftEstimator::default();
        run(&mut e, 0.0, 20, 5, 1_000.0);
        let base = 20 * 1_000_000;
        // One and a half seconds arrive together.
        for i in 1..=30 {
            let seen = e.observe(CHUNK as usize, base + 1_505_000 + i);
            assert!(seen.discontinuity.is_none());
        }
        let seen = e.observe(CHUNK as usize, base + 1_555_000);
        assert!(!seen.suspect);
    }

    #[test]
    fn lost_samples_are_found_where_they_went_missing() {
        let mut e = DriftEstimator::default();
        run(&mut e, 0.0, 20, 5, 1_000.0);
        let base = 20 * 1_000_000;
        let lost_at = e.frames;
        let mut found = None;
        for i in 1..=60 {
            let seen = e.observe(CHUNK as usize, base + 700_000 + i * 50_000 + 5_000);
            found = found.or(seen.discontinuity);
        }
        let found = found.expect("the gap was missed");
        assert_eq!(found.at, lost_at);
        assert!((found.shift_us - 700_000).abs() < 3_000, "{found:?}");
    }

    #[test]
    fn a_backlog_before_the_loss_stays_before_the_gap() {
        // Delivery stalls 3 s; the first 2 s survive in the ring.
        let mut e = DriftEstimator::default();
        run(&mut e, 0.0, 20, 5, 1_000.0);
        let base = 20 * 1_000_000;
        let first = e.frames;
        for i in 1..=40 {
            assert!(e
                .observe(CHUNK as usize, base + 3_005_000 + i)
                .discontinuity
                .is_none());
        }
        let mut found = None;
        for i in 1..=40 {
            let seen = e.observe(CHUNK as usize, base + 3_005_000 + i * 50_000);
            found = found.or(seen.discontinuity);
        }
        let found = found.expect("the gap was missed");
        assert!(
            (found.at - (first + 32_000)).abs() <= CHUNK,
            "{found:?} from {first}"
        );
        assert!((found.shift_us - 1_000_000).abs() < 60_000, "{found:?}");
    }

    #[test]
    fn a_new_stream_jumps_the_index_and_keeps_the_drift() {
        let mut e = DriftEstimator::default();
        run(&mut e, 100.0, 300, 60, 5_000.0);
        let before = e.frames;
        let ppm = e.drift_ppm();
        e.new_stream();
        let seen = e.observe(CHUNK as usize, 400_000_000);
        assert!(seen.first > before);
        assert_eq!(seen.end_host_us, 400_000_000);
        assert_eq!(e.drift_ppm(), ppm);
    }

    #[test]
    fn frames_are_located_inside_a_chunk() {
        let o = Observation {
            first: 0,
            start_host_us: 1_000,
            end_host_us: 51_000,
            suspect: false,
            discontinuity: None,
        };
        assert_eq!(frame_at(&o, 800, 0), 0);
        assert_eq!(frame_at(&o, 800, 26_000), 400);
        assert_eq!(frame_at(&o, 800, 51_000), 800);
        assert_eq!(frame_at(&o, 800, 99_000), 800);
    }
}
