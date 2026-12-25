//! All tracks on one timeline. Mixing them keeps a voice picked up by two
//! microphones from appearing twice. The microphones and the computer's sound
//! are also kept apart, to tell who speaks.

use crate::reader::{ms_to_samples, samples_to_ms};
use crate::speakers::Side;
use md_types::SAMPLE_RATE;
use std::ops::Range;
use zeroize::{Zeroize, Zeroizing};

pub struct Mix {
    /// Meeting position of the first sample.
    base: Option<i64>,
    room: Sound,
    /// Empty unless the computer's sound is recorded.
    call: Sound,
    /// Where each track's audio ends.
    ends: Vec<i64>,
}

impl Mix {
    pub fn new() -> Self {
        Self {
            base: None,
            room: Sound(vec![]),
            call: Sound(vec![]),
            ends: vec![],
        }
    }

    pub fn add(&mut self, track: usize, sides: &[Side], start_us: i64, pcm: &[i16]) {
        self.ends.resize(sides.len(), i64::MIN);
        const JITTER: i64 = 800;
        let mut at = start_us * SAMPLE_RATE as i64 / 1_000_000;
        if self.ends[track] != i64::MIN && (at - self.ends[track]).abs() < JITTER {
            at = self.ends[track];
        }
        self.ends[track] = at + pcm.len() as i64;
        let base = *self.base.get_or_insert(at);
        // Audio older than what has been shown is no longer useful.
        let skip = (base - at).clamp(0, pcm.len() as i64) as usize;
        let from = (at.max(base) - base) as usize;
        let sound = match sides[track] {
            Side::Room => &mut self.room,
            Side::Call => &mut self.call,
        };
        sound.add(from, &pcm[skip..]);
    }

    pub fn is_after_gap(&self, start_us: i64) -> bool {
        const GAP: i64 = 5 * SAMPLE_RATE as i64;
        let at = start_us * SAMPLE_RATE as i64 / 1_000_000;
        self.base
            .is_some_and(|base| at > base + self.len() as i64 + GAP)
    }

    /// Nothing more comes: a little silence brings out what still waits.
    pub fn end(&mut self) {
        const SILENCE: i64 = SAMPLE_RATE as i64;
        let Some(base) = self.base else { return };
        let last = self.ends.iter().copied().max().unwrap_or(base) + SILENCE;
        self.ends.fill(last);
        self.room.grow((last - base).max(0) as usize);
    }

    fn len(&self) -> usize {
        self.room.0.len().max(self.call.0.len())
    }

    /// Meeting position of the first sample.
    pub fn base(&self) -> i64 {
        self.base.unwrap_or(0)
    }

    pub fn start_ms(&self) -> i64 {
        samples_to_ms(self.base() as usize)
    }

    /// Audio every microphone has delivered. One that has gone quiet, such as
    /// an unplugged one, holds the others up for a second at most.
    pub fn ready_ms(&self) -> i64 {
        let Some(base) = self.base else { return 0 };
        let last = self.ends.iter().copied().max().unwrap_or(base);
        let first = self.ends.iter().copied().min().unwrap_or(base);
        let ready = first.max(last - SAMPLE_RATE as i64).max(base) - base;
        samples_to_ms((ready as usize).min(self.len()))
    }

    /// Everything heard in these samples.
    pub fn all(&self, range: Range<usize>) -> Zeroizing<Vec<i16>> {
        let mut out = self.side(Side::Room, range.clone());
        let call = &self.call.0;
        let call = &call[range.start.min(call.len())..range.end.min(call.len())];
        for (mixed, s) in out.iter_mut().zip(call) {
            *mixed = mixed.saturating_add(*s);
        }
        out
    }

    /// One side alone. Silence where it delivered nothing.
    pub fn side(&self, side: Side, range: Range<usize>) -> Zeroizing<Vec<i16>> {
        let Sound(all) = match side {
            Side::Room => &self.room,
            Side::Call => &self.call,
        };
        // Filled in place, so that no copy of the audio is left behind.
        let mut out = Zeroizing::new(vec![0; range.len()]);
        let from = &all[range.start.min(all.len())..range.end.min(all.len())];
        out[..from.len()].copy_from_slice(from);
        out
    }

    pub fn consume(&mut self, ms: i64) {
        let n = ms_to_samples(ms).min(self.len());
        self.room.consume(n);
        self.call.consume(n);
        if let Some(base) = &mut self.base {
            *base += n as i64;
        }
    }
}

struct Sound(Vec<i16>);

impl Sound {
    fn add(&mut self, from: usize, pcm: &[i16]) {
        if self.0.len() < from + pcm.len() {
            self.grow(from + pcm.len());
        }
        for (mixed, s) in self.0[from..].iter_mut().zip(pcm) {
            *mixed = mixed.saturating_add(*s);
        }
    }

    /// Longer, without leaving a copy of the audio behind.
    fn grow(&mut self, len: usize) {
        if len > self.0.capacity() {
            let mut larger = Vec::with_capacity(len.next_power_of_two());
            larger.extend_from_slice(&self.0);
            self.0.zeroize();
            self.0 = larger;
        }
        self.0.resize(len, 0);
    }

    fn consume(&mut self, n: usize) {
        let n = n.min(self.0.len());
        let left = self.0.len() - n;
        self.0.copy_within(n.., 0);
        self.0[left..].zeroize();
        self.0.truncate(left);
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: [Side; 2] = [Side::Room; 2];

    #[test]
    fn microphones_are_mixed_on_the_meeting_timeline() {
        let mut mix = Mix::new();
        mix.add(0, &ROOM, 1_000_000, &[100; 16_000]);
        assert_eq!(mix.ready_ms(), 0, "waits for the second microphone");
        mix.add(1, &ROOM, 1_500_000, &[20; 16_000]);
        assert_eq!((mix.start_ms(), mix.ready_ms()), (1000, 1000));
        let all = mix.all(0..24_000);
        assert_eq!((all[0], all[8_000], all[16_000]), (100, 120, 20));
        mix.consume(600);
        assert_eq!((mix.start_ms(), mix.ready_ms()), (1600, 400));
    }

    #[test]
    fn a_silent_microphone_does_not_hold_the_others_up() {
        let mut mix = Mix::new();
        mix.add(1, &ROOM, 0, &[1; 1600]);
        mix.add(0, &ROOM, 0, &[1; 80_000]);
        assert_eq!(mix.ready_ms(), 4000);
    }

    #[test]
    fn both_sides_of_a_call_are_mixed_and_kept_apart() {
        let mut mix = Mix::new();
        mix.add(0, &[Side::Room, Side::Call], 0, &[100; 1600]);
        mix.add(1, &[Side::Room, Side::Call], 50_000, &[20; 1600]);
        assert_eq!(mix.all(0..2400)[1000], 120);
        assert_eq!(mix.side(Side::Room, 0..2400)[1000], 100);
        assert_eq!(mix.side(Side::Call, 0..2400)[1000], 20);
        mix.consume(100);
        assert_eq!(*mix.all(0..800), [20; 800]);
        assert_eq!(*mix.side(Side::Room, 0..800), [0; 800]);
    }
}
