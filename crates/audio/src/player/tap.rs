//! The end of the line that the sound output pulls from. It runs on the
//! output's own thread, so it never waits and never reads storage.

use std::sync::{
    atomic::{AtomicU64, AtomicUsize, Ordering},
    mpsc::{Receiver, Sender, TryRecvError},
    Arc,
};

use md_types::SAMPLE_RATE;
use zeroize::Zeroizing;

/// Silence after the last sample, for what the output itself still holds.
const TAIL: usize = SAMPLE_RATE as usize / 4;

/// A tenth of a second of sound on its way out.
pub(super) struct Chunk {
    pub samples: Zeroizing<Vec<i16>>,
    /// The place in the sound of its first sample.
    pub start: usize,
    /// How much of the sound each sample stands for: the speed.
    pub step: f32,
    /// Which run it belongs to. One from before a jump is thrown away.
    pub run: u64,
    pub last: bool,
}

/// What the player and the output both see.
#[derive(Default)]
pub(super) struct Shared {
    /// Raised by every jump, pause and change of speed.
    pub run: AtomicU64,
    /// The place in the sound that is on its way out now, and in which run.
    pub heard: AtomicUsize,
    pub heard_run: AtomicU64,
}

/// What the output tells the player.
pub(super) enum Signal {
    /// All of this run has been played.
    Drained(u64),
    /// The output went away.
    Lost,
}

pub struct Tap {
    chunks: Receiver<Chunk>,
    shared: Arc<Shared>,
    tell: Sender<Signal>,
    now: Option<(Chunk, usize)>,
    run: u64,
    /// Four samples around the place being played, for a smooth curve.
    around: [f32; 4],
    /// How far between the middle two, in parts of the output's rate.
    part: u64,
    /// Silence still to come once the sound is over.
    tail: Option<usize>,
    heard: Option<usize>,
}

impl Tap {
    pub(super) fn new(chunks: Receiver<Chunk>, shared: Arc<Shared>, tell: Sender<Signal>) -> Self {
        Self {
            chunks,
            run: shared.run.load(Ordering::Acquire),
            shared,
            tell,
            now: None,
            around: [0.0; 4],
            part: 0,
            tail: None,
            heard: None,
        }
    }

    /// Fills frames of `channels` samples at `rate`, all channels alike. With
    /// nothing to play yet it is silence, and the sound goes on where it was.
    pub fn fill(&mut self, out: &mut [f32], channels: usize, rate: u32) {
        let run = self.shared.run.load(Ordering::Acquire);
        if run != self.run {
            (self.run, self.now, self.tail, self.heard) = (run, None, None, None);
            (self.around, self.part) = ([0.0; 4], 0);
        }
        let rate = u64::from(rate).max(1);
        for frame in out.chunks_mut(channels.max(1)) {
            frame.fill(self.next(rate));
        }
        if let Some(heard) = self.heard {
            self.shared.heard.store(heard, Ordering::Release);
            self.shared.heard_run.store(self.run, Ordering::Release);
        }
    }

    /// To be called when the output is lost.
    pub fn lost(&self) -> impl Fn() + Send + 'static {
        let tell = self.tell.clone();
        move || {
            let _ = tell.send(Signal::Lost);
        }
    }

    fn next(&mut self, rate: u64) -> f32 {
        while self.part >= rate {
            let Some(sample) = self.pull() else {
                return 0.0;
            };
            self.around.rotate_left(1);
            self.around[3] = sample;
            self.part -= rate;
        }
        let t = self.part as f32 / rate as f32;
        self.part += u64::from(SAMPLE_RATE);
        let [a, b, c, d] = self.around;
        // Catmull-Rom: clean enough for speech, and nothing is allocated.
        let bend = (3.0 * (b - c) + d - a) * t + 2.0 * a - 5.0 * b + 4.0 * c - d;
        b + 0.5 * t * (c - a + t * bend)
    }

    /// The next sample of this run, or nothing while it is still being read.
    fn pull(&mut self) -> Option<f32> {
        loop {
            if let Some(left) = self.tail.as_mut() {
                if *left == 1 {
                    let _ = self.tell.send(Signal::Drained(self.run));
                }
                *left = left.saturating_sub(1);
                return Some(0.0);
            }
            if let Some((chunk, at)) = self.now.as_mut() {
                if let Some(&sample) = chunk.samples.get(*at) {
                    self.heard = Some(chunk.start + (*at as f32 * chunk.step) as usize);
                    *at += 1;
                    return Some(f32::from(sample) / 32_768.0);
                }
                if chunk.last {
                    self.tail = Some(TAIL);
                }
                self.now = None;
                continue;
            }
            match self.chunks.try_recv() {
                Ok(chunk) if chunk.run == self.run => self.now = Some((chunk, 0)),
                Ok(_) => {}
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{channel, sync_channel};

    use super::*;

    #[test]
    fn an_output_at_another_rate_keeps_pitch_length_and_level() {
        let tone = |i: f64, rate: f64| (std::f64::consts::TAU * 500.0 * i / rate).sin();
        for rate in [16_000_u32, 44_100, 48_000] {
            let (send, chunks) = sync_channel(10);
            for piece in 0..10 {
                let samples = (piece * 1_600..(piece + 1) * 1_600)
                    .map(|i| (tone(f64::from(i), 16_000.0) * 16_384.0) as i16)
                    .collect();
                let chunk = Chunk {
                    samples: Zeroizing::new(samples),
                    start: piece as usize * 1_600,
                    step: 1.0,
                    run: 0,
                    last: piece == 9,
                };
                send.try_send(chunk).ok().unwrap();
            }
            let (tell, told) = channel();
            let shared = Arc::<Shared>::default();
            let mut tap = Tap::new(chunks, shared.clone(), tell);
            // Two channels, to see that both get the same.
            let mut out = vec![0.0; 2 * rate as usize];
            tap.fill(&mut out, 2, rate);
            // The curve needs the three samples after the one it plays.
            let late = 3.0 * f64::from(rate) / 16_000.0;
            for (i, frame) in out
                .chunks(2)
                .enumerate()
                .skip(100)
                .take(rate as usize - 200)
            {
                let expected = 0.5 * tone(i as f64 - late, f64::from(rate));
                assert!(
                    (f64::from(frame[0]) - expected).abs() < 0.005,
                    "{rate} Hz, frame {i}"
                );
                assert_eq!(frame[0], frame[1]);
            }
            assert!(told.try_recv().is_err(), "the output still holds the end");
            assert!(shared.heard.load(Ordering::Acquire) >= 15_990);
            tap.fill(&mut out, 2, rate);
            assert!(matches!(told.try_recv(), Ok(Signal::Drained(0))));
            assert!(out[100..].iter().all(|s| *s == 0.0));
        }
    }
}
