//! The microphone of a dictation. Its sound goes to the listener and nowhere
//! else.

use super::words::{DictationEvent, Words};
use crate::live::tee::Heard;
use crate::speakers::Side;
use md_audio::{Capture, CaptureConfig};
use md_types::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::time::Duration;
use zeroize::Zeroizing;

/// More than three minutes while a model loads.
const CHUNKS: usize = 4096;
/// Some microphones deliver pure silence at first, others whenever nobody
/// speaks. After this much of it, it is taken to be the second kind.
const PURE_SILENCE_US: i64 = 1_000_000;
/// What is drawn as nothing and as full, in dB.
const QUIET_DB: f32 = -55.0;
const LOUD_DB: f32 = -8.0;

/// Open until dropped, which passes on what it has heard and then drops the
/// writer.
pub type Microphone = Box<dyn Send>;

/// Opens the first of these microphones that is connected, or the usual one.
pub type Open =
    Arc<dyn Fn(&[TrackSource], Box<dyn BlockWriter>) -> Result<Microphone> + Send + Sync>;

/// Set when sound had to be left out.
#[derive(Clone, Default)]
pub struct Overflow(Arc<AtomicBool>);

impl Overflow {
    pub fn has_happened(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

pub struct Ear {
    listener: SyncSender<Heard>,
    sides: Arc<[Side]>,
    words: Arc<Words>,
    overflow: Overflow,
    first_us: Option<i64>,
    hearing: bool,
}

impl Ear {
    pub fn new(words: Arc<Words>) -> (Self, Receiver<Heard>, Overflow) {
        let (listener, heard) = sync_channel(CHUNKS);
        let overflow = Overflow::default();
        let ear = Self {
            listener,
            sides: Arc::new([Side::Room]),
            words,
            overflow: overflow.clone(),
            first_us: None,
            hearing: false,
        };
        (ear, heard, overflow)
    }
}

impl BlockWriter for Ear {
    /// Not stored: `preview` has passed it on already.
    fn write(&mut self, _: PcmBlock) -> Result<()> {
        Ok(())
    }

    fn preview(&mut self, start_us: i64, samples: &[i16]) {
        // Words left out in the middle would not be noticed, so nothing
        // follows them either.
        if self.overflow.has_happened() {
            return;
        }
        let heard = Heard {
            group: 0,
            sides: self.sides.clone(),
            track: 0,
            start_us,
            samples: Zeroizing::new(samples.to_vec()),
        };
        if let Err(std::sync::mpsc::TrySendError::Full(_)) = self.listener.try_send(heard) {
            self.overflow.0.store(true, Ordering::Release);
            return;
        }
        if !self.hearing {
            let first = *self.first_us.get_or_insert(start_us);
            let real = samples.iter().any(|s| *s != 0);
            if !real && start_us - first < PURE_SILENCE_US {
                return;
            }
            self.hearing = true;
            self.words.send(DictationEvent::Hearing);
        }
        self.words.send(DictationEvent::Level(level(samples)));
    }
}

fn level(samples: &[i16]) -> f32 {
    let power: f32 = samples.iter().map(|s| f32::from(*s).powi(2)).sum();
    let rms = (power / samples.len().max(1) as f32).sqrt() / 32_768.0;
    let db = 20.0 * rms.max(1e-6).log10();
    ((db - QUIET_DB) / (LOUD_DB - QUIET_DB)).clamp(0.0, 1.0)
}

pub fn open(wanted: &[TrackSource], ear: Box<dyn BlockWriter>) -> Result<Microphone> {
    let devices = md_audio::input_devices()?;
    let id = choose(wanted, &devices).ok_or_else(|| {
        AppError::new(ErrorCode::DeviceUnavailable, "No microphone is connected.")
            .with_action("Connect a microphone, then try again.")
    })?;
    let source = TrackSource {
        device_id: id.to_owned(),
        separate_channels: false,
        participant: None,
    };
    let config = CaptureConfig {
        // Nothing is stored, so nothing needs to be collected for long.
        block: Duration::from_secs(1),
        stop_timeout: Duration::from_secs(2),
        ..CaptureConfig::default()
    };
    let capture = Capture::open_with(&[source], config)?;
    capture.start(vec![ear])?;
    Ok(Box::new(capture))
}

fn choose<'a>(wanted: &[TrackSource], devices: &'a [InputDevice]) -> Option<&'a str> {
    let connected = |s: &TrackSource| devices.iter().find(|d| d.id == s.device_id);
    let mut wanted = wanted.iter().filter(|s| !s.is_computer());
    let found = wanted
        .find_map(connected)
        .or_else(|| devices.iter().find(|d| d.is_default))
        .or(devices.first());
    found.map(|d| d.id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_connected_microphone_of_the_settings_is_used() {
        let device = |id: &str, is_default| InputDevice {
            id: id.into(),
            name: id.into(),
            channels: 1,
            is_default,
        };
        let source = |id: &str| TrackSource {
            device_id: id.into(),
            separate_channels: false,
            participant: None,
        };
        let devices = [device("a", false), device("b", true), device("c", false)];
        let wanted = [source("gone"), source("c"), source("a")];
        assert_eq!(choose(&wanted, &devices), Some("c"));
        assert_eq!(choose(&wanted[..1], &devices), Some("b"));
        assert_eq!(choose(&[], &devices[..1]), Some("a"));
        assert_eq!(choose(&wanted, &[]), None);
    }

    #[test]
    fn loudness_is_drawn_between_nothing_and_full() {
        assert_eq!(level(&[0; 800]), 0.0);
        assert_eq!(level(&[i16::MAX; 800]), 1.0);
        assert!((0.3..0.7).contains(&level(&[1000; 800])));
        assert_eq!(level(&[]), 0.0);
    }
}
