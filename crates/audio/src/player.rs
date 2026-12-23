//! Plays a passage of 16 kHz mono audio from memory on the default output.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, sync_channel, Sender},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    thread::{Builder, JoinHandle},
    time::Duration,
};

use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    SampleFormat,
};
use md_types::{AppError, ErrorCode, Result, SAMPLE_RATE};
use zeroize::Zeroizing;

/// One passage at a time. Dropping it stops playback.
#[derive(Default)]
pub struct Player {
    current: Mutex<Option<Playback>>,
}

struct Playback {
    stop: Sender<()>,
    playing: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Player {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces whatever is playing. Returns once sound is about to start.
    pub fn play(&self, samples: Zeroizing<Vec<i16>>) -> Result<()> {
        let mut current = self.lock();
        end(current.take());
        let playing = Arc::new(AtomicBool::new(true));
        let (stop, stopped) = channel();
        let (ready, is_ready) = sync_channel(1);
        let (active, wake) = (Arc::clone(&playing), stop.clone());
        // The stream lives and dies on one thread, and its samples with it.
        let thread = Builder::new()
            .name("md-audio-playback".into())
            .spawn(move || {
                match open_stream(samples, wake) {
                    Ok(_stream) => {
                        let _ = ready.send(Ok(()));
                        // Ended, stopped, or the output device was lost.
                        let _ = stopped.recv();
                    }
                    Err(error) => {
                        let _ = ready.send(Err(error));
                    }
                }
                active.store(false, Ordering::Release);
            })
            .map_err(|_| unavailable())?;
        is_ready.recv().map_err(|_| unavailable())??;
        *current = Some(Playback {
            stop,
            playing,
            thread,
        });
        Ok(())
    }

    /// Silences and wipes the passage before returning.
    pub fn stop(&self) {
        end(self.lock().take());
    }

    pub fn is_playing(&self) -> bool {
        self.lock()
            .as_ref()
            .is_some_and(|p| p.playing.load(Ordering::Acquire))
    }

    fn lock(&self) -> MutexGuard<'_, Option<Playback>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop();
    }
}

fn end(playback: Option<Playback>) {
    if let Some(playback) = playback {
        let _ = playback.stop.send(());
        let _ = playback.thread.join();
    }
}

fn unavailable() -> AppError {
    AppError::new(ErrorCode::DeviceUnavailable, "Audio could not be played.")
        .with_action("Check the sound output in System Settings.")
}

fn open_stream(samples: Zeroizing<Vec<i16>>, done: Sender<()>) -> Result<cpal::Stream> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(unavailable)?;
    let supported = device.default_output_config().map_err(|_| unavailable())?;
    if supported.sample_format() != SampleFormat::F32 {
        return Err(unavailable());
    }
    let config = supported.config();
    let channels = usize::from(config.channels).max(1);
    let mut voice = Voice::new(samples, config.sample_rate);
    let lost = done.clone();
    // The device's own buffers still hold the end when the voice runs out.
    let mut tail_frames = config.sample_rate as usize / 4;
    let stream = device
        .build_output_stream::<f32, _, _>(
            config,
            move |out, _| {
                for frame in out.chunks_mut(channels) {
                    let sample = voice.next().unwrap_or_else(|| {
                        if tail_frames == 1 {
                            let _ = done.send(());
                        }
                        tail_frames = tail_frames.saturating_sub(1);
                        0.0
                    });
                    frame.fill(sample);
                }
            },
            move |_| {
                let _ = lost.send(());
            },
            Some(Duration::from_secs(5)),
        )
        .map_err(|_| unavailable())?;
    stream.play().map_err(|_| unavailable())?;
    Ok(stream)
}

/// Reads samples at another rate by cubic interpolation, which is clean enough
/// for checking speech and needs no allocation on the audio thread.
struct Voice {
    samples: Zeroizing<Vec<i16>>,
    /// Output frames so far; the position is exact however long it plays.
    frame: u64,
    rate: u64,
}

impl Voice {
    fn new(samples: Zeroizing<Vec<i16>>, rate: u32) -> Self {
        Self {
            samples,
            frame: 0,
            rate: u64::from(rate).max(1),
        }
    }

    fn at(&self, index: i64) -> f32 {
        let sample = usize::try_from(index)
            .ok()
            .and_then(|i| self.samples.get(i));
        sample.map_or(0.0, |&s| f32::from(s) / 32_768.0)
    }
}

impl Iterator for Voice {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let scaled = self.frame * u64::from(SAMPLE_RATE);
        let index = (scaled / self.rate) as i64;
        if index as usize >= self.samples.len() {
            return None;
        }
        let t = (scaled % self.rate) as f32 / self.rate as f32;
        self.frame += 1;
        let [a, b, c, d] = [-1, 0, 1, 2].map(|offset| self.at(index + offset));
        // Catmull-Rom.
        let bend = (3.0 * (b - c) + d - a) * t + 2.0 * a - 5.0 * b + 4.0 * c - d;
        Some(b + 0.5 * t * (c - a + t * bend))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_keeps_pitch_length_and_level() {
        let tone = |i: usize, rate: f64| (std::f64::consts::TAU * 500.0 * i as f64 / rate).sin();
        let samples = (0..16_000)
            .map(|i| (tone(i, 16_000.0) * 16_384.0) as i16)
            .collect();
        for rate in [16_000, 44_100, 48_000] {
            let voice = Voice::new(Zeroizing::new(Vec::clone(&samples)), rate);
            let out: Vec<f32> = voice.collect();
            assert_eq!(out.len(), rate as usize);
            for (i, &s) in out.iter().enumerate().skip(100).take(rate as usize - 200) {
                let expected = 0.5 * tone(i, f64::from(rate));
                assert!(
                    (f64::from(s) - expected).abs() < 0.005,
                    "{rate} Hz, frame {i}"
                );
            }
        }
    }

    #[test]
    fn nothing_plays_until_asked() {
        let player = Player::new();
        assert!(!player.is_playing());
        player.stop();
    }

    #[test]
    #[ignore = "plays a quiet half-second tone on the default output"]
    fn plays_to_the_end_and_stops() {
        let tone: Vec<i16> = (0..8_000)
            .map(|i| ((i as f32 * 0.17).sin() * 1_000.0) as i16)
            .collect();
        let player = Player::new();
        player.play(Zeroizing::new(tone.clone())).unwrap();
        assert!(player.is_playing());
        std::thread::sleep(Duration::from_millis(1_500));
        assert!(!player.is_playing());
        player.play(Zeroizing::new(tone)).unwrap();
        player.stop();
        assert!(!player.is_playing());
    }
}
