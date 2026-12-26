//! Turns one device's audio into level readings and track chunks. Runs on the
//! recorder's delivery thread, so it only computes and copies.

use std::sync::{atomic::Ordering, Arc, Mutex};

use handy_recorder::{AudioChunk, Sink};
use zeroize::{Zeroize, Zeroizing};

use super::{
    feed::{Chunk, Feed},
    mic::CHUNK_FRAMES,
    shared::{lock, Shared, TrackStatus},
};
use crate::{
    drift::{frame_at, DriftEstimator},
    level::LevelMeter,
};

pub struct Device {
    shared: Arc<Shared>,
    tracks: Vec<Arc<TrackStatus>>,
    separate: bool,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Which opening of the device may deliver. Late audio from a replaced
    /// stream is ignored.
    generation: u64,
    estimator: DriftEstimator,
    meters: Vec<LevelMeter>,
    /// One per track while recording.
    feeds: Vec<Feed>,
    /// The track being processed; wiped after every chunk.
    mono: Zeroizing<Vec<f32>>,
}

/// Lent to the recorder.
pub struct DeviceSink {
    device: Arc<Device>,
    generation: u64,
}

impl Sink for DeviceSink {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        self.device.process(self.generation, &chunk);
    }
}

impl Device {
    pub fn new(shared: Arc<Shared>, tracks: Vec<Arc<TrackStatus>>, separate: bool) -> Self {
        let meters = tracks.iter().map(|_| LevelMeter::default()).collect();
        let state = Mutex::new(State {
            meters,
            mono: Zeroizing::new(Vec::with_capacity(CHUNK_FRAMES)),
            ..State::default()
        });
        Self {
            shared,
            tracks,
            separate,
            state,
        }
    }

    /// A sink for a newly opened stream; earlier sinks go quiet.
    pub fn sink(self: &Arc<Self>) -> DeviceSink {
        let mut state = lock(&self.state);
        state.generation += 1;
        state.estimator.new_stream();
        DeviceSink {
            device: Arc::clone(self),
            generation: state.generation,
        }
    }

    pub fn set_feeds(&self, feeds: Vec<Feed>) {
        lock(&self.state).feeds = feeds;
    }

    pub fn tracks(&self) -> &[Arc<TrackStatus>] {
        &self.tracks
    }

    pub fn disconnected(&self) {
        for track in &self.tracks {
            track.connected.store(false, Ordering::Release);
        }
    }

    pub fn is_connected(&self) -> bool {
        self.tracks
            .iter()
            .any(|t| t.connected.load(Ordering::Acquire))
    }

    fn process(&self, generation: u64, chunk: &AudioChunk<'_>) {
        let arrival = self.shared.clock.now_us();
        let channels = usize::from(chunk.channels).max(1);
        let frames = chunk.valid_frames;
        let samples = &chunk.samples[..frames * channels];
        let mut state = lock(&self.state);
        if state.generation != generation || frames == 0 {
            return;
        }
        let state = &mut *state;
        // Read once, so that every track of this device changes at the same sample.
        let muted = self.shared.muted.load(Ordering::Acquire);

        let seen = state.estimator.observe(frames, arrival);
        let pieces = if self.shared.faulted() || state.feeds.is_empty() {
            Vec::new()
        } else {
            lock(&self.shared.timeline).pieces(seen.start_host_us, seen.end_host_us)
        };

        for (index, track) in self.tracks.iter().enumerate() {
            // After a reconnect the device may offer fewer channels.
            if self.separate && index >= channels {
                track.connected.store(false, Ordering::Release);
                continue;
            }
            let raw_peak = if self.separate {
                read_channel(samples, channels, index, &mut state.mono)
            } else {
                average(samples, channels, &mut state.mono)
            };

            let level = state.meters[index].push(&state.mono, raw_peak);
            *lock(&track.level) = (level, arrival);
            track.connected.store(true, Ordering::Release);
            if let Some(ppm) = state.estimator.drift_ppm() {
                track.set_drift_ppm(ppm);
            }

            let Some(feed) = state.feeds.get(index) else {
                continue;
            };
            // After the level, which goes on saying whether the microphone
            // works. Silence takes the place of the voice sample by sample:
            // nothing of it is kept, and the live words hear nothing either.
            if muted && !track.computer {
                state.mono.fill(0.0);
            }
            if let Some(found) = seen.discontinuity {
                feed.notice(found);
            }
            for piece in &pieces {
                let from = frame_at(&seen, frames, piece.host_start);
                let to = frame_at(&seen, frames, piece.host_end);
                if to <= from {
                    continue;
                }
                let part = Chunk {
                    first: seen.first + from as i64,
                    epoch: piece.epoch,
                    start_us: piece.start_us,
                    end_us: piece.end_us,
                    suspect: seen.suspect,
                    samples: Zeroizing::default(),
                };
                feed.push(part, &state.mono[from..to]);
            }
        }
        state.mono.zeroize();
    }
}

/// Copies one channel out of interleaved samples and returns its peak.
fn read_channel(samples: &[f32], channels: usize, index: usize, mono: &mut Vec<f32>) -> f32 {
    mono.clear();
    let mut peak = 0f32;
    for frame in samples.chunks_exact(channels) {
        peak = peak.max(frame[index].abs());
        mono.push(frame[index]);
    }
    peak
}

/// Averages all channels and returns the highest peak among them.
fn average(samples: &[f32], channels: usize, mono: &mut Vec<f32>) -> f32 {
    mono.clear();
    let mut peak = 0f32;
    for frame in samples.chunks_exact(channels) {
        let mut sum = 0.0;
        for sample in frame {
            peak = peak.max(sample.abs());
            sum += sample;
        }
        mono.push(sum / channels as f32);
    }
    peak
}
