//! Catches up after a delay, as while a call connects. The service hears at
//! the pace of speech however fast sound arrives, so what waits is made
//! shorter: long pauses are left out, and speech goes a little quicker at the
//! same pitch.

use super::opus::FRAME;
use std::collections::VecDeque;
use zeroize::Zeroize;

/// A shorter delay than this is not worth touching the sound for.
const LATE: usize = 5 * FRAME;
/// Frames of a pause that stay, so that sentences do not run together.
const PAUSE: usize = 10;
/// With more than this waiting, half of that.
const FAR_BEHIND: usize = 25 * FRAME;
/// What is cut out at once: one or more periods of a voice.
const LEAST: usize = FRAME / 4;
const MOST: usize = FRAME * 3 / 5;
/// Over this many samples both sides of a cut are blended.
const BLEND: usize = FRAME / 2;
/// Of the loudest lately, below which nobody speaks.
const QUIET: f32 = 0.04;
const SILENT: f32 = 30.0;

#[derive(Default)]
pub struct Pace {
    loudest: f32,
    quiet: usize,
}

impl Pace {
    /// Shortens the beginning of what waits, just before a frame is taken.
    pub fn catch_up(&mut self, waiting: &mut VecDeque<i16>) {
        while waiting.len() >= FRAME {
            let level = level(waiting);
            self.loudest = (self.loudest * 0.998).max(level);
            if level > (self.loudest * QUIET).max(SILENT) {
                self.quiet = 0;
                break;
            }
            self.quiet += 1;
            let far = waiting.len() > FAR_BEHIND;
            if self.quiet <= if far { PAUSE / 2 } else { PAUSE } || waiting.len() < LATE {
                return;
            }
            drop_first(waiting, FRAME);
        }
        if waiting.len() > LATE {
            let period = period(waiting);
            for i in 0..BLEND {
                let later = i32::from(waiting[i + period]);
                let now = i32::from(waiting[i]);
                let (i, all) = (i as i32, BLEND as i32);
                waiting[i as usize + period] = ((now * (all - i) + later * i) / all) as i16;
            }
            drop_first(waiting, period);
        }
    }
}

fn drop_first(waiting: &mut VecDeque<i16>, samples: usize) {
    waiting.drain(..samples).for_each(|mut s| s.zeroize());
}

fn level(waiting: &VecDeque<i16>) -> f32 {
    let sum: f32 = waiting
        .iter()
        .take(FRAME)
        .map(|s| f32::from(*s).powi(2))
        .sum();
    (sum / FRAME as f32).sqrt()
}

/// The shift at which the sound is most like itself.
fn period(waiting: &VecDeque<i16>) -> usize {
    let at = |i: usize| f32::from(waiting[i]);
    let likeness = |shift: usize| {
        let (mut both, mut energy) = (0.0, 1.0);
        for i in 0..BLEND {
            both += at(i) * at(i + shift);
            energy += at(i + shift).powi(2);
        }
        both / energy.sqrt()
    };
    (LEAST..=MOST)
        .max_by(|a, b| likeness(*a).total_cmp(&likeness(*b)))
        .unwrap_or(LEAST)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(ms: usize) -> impl Iterator<Item = i16> {
        (0..ms * 16).map(|i| ((i as f32 * 0.05).sin() * 8000.0) as i16)
    }

    /// The frames that come out, and what they hold.
    fn sent(mut waiting: VecDeque<i16>) -> Vec<i16> {
        let mut pace = Pace::default();
        let mut out = vec![];
        while !waiting.is_empty() {
            pace.catch_up(&mut waiting);
            out.extend(waiting.drain(..FRAME.min(waiting.len())));
        }
        out
    }

    #[test]
    fn late_speech_goes_quicker_without_clicks_and_keeps_its_pitch() {
        let out = sent(tone(4000).collect());
        let quicker = 64_000.0 / out.len() as f32;
        assert!((1.2..1.65).contains(&quicker), "{quicker}");
        let step = out
            .windows(2)
            .map(|w| (i32::from(w[1]) - i32::from(w[0])).abs());
        assert!(step.max().unwrap() < 800);
        let crossings = |s: &[i16]| s.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count();
        let before: Vec<i16> = tone(4000).collect();
        let pitch = |s: &[i16]| crossings(s) as f32 / s.len() as f32;
        assert!((pitch(&out) / pitch(&before) - 1.0).abs() < 0.05);
    }

    #[test]
    fn long_pauses_are_left_out() {
        let sound: VecDeque<i16> = tone(500).chain([3; 48_000]).chain(tone(500)).collect();
        assert!(sent(sound).len() < 1500 * 16);
    }

    #[test]
    fn nothing_changes_while_there_is_no_delay() {
        let now: VecDeque<i16> = tone(100).collect();
        let mut waiting = now.clone();
        Pace::default().catch_up(&mut waiting);
        assert_eq!(waiting, now);
    }
}
