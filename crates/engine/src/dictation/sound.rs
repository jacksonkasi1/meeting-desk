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

/// Opens the first of these microphones that is connected, or another one.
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
    let capture = first_that_opens(&in_turn(wanted, &devices), |id| {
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
        Capture::open_with(&[source], config)
    })?;
    capture.start(vec![ear])?;
    Ok(Box::new(capture))
}

/// Which microphones to try: the chosen one twice, as one that just woke up
/// can fail once, then the usual one, then all others.
fn in_turn<'a>(wanted: &[TrackSource], devices: &'a [InputDevice]) -> Vec<&'a str> {
    let real = || devices.iter().filter(|d| d.id != COMPUTER_SOUND);
    let chosen = wanted
        .iter()
        .find_map(|s| real().find(|d| d.id == s.device_id));
    let usual = real().find(|d| d.is_default);
    let Some(first) = chosen.or(usual).or_else(|| real().next()) else {
        return vec![];
    };
    let mut out = vec![&*first.id, &*first.id];
    for device in usual.into_iter().chain(real()) {
        if !out.contains(&&*device.id) {
            out.push(&device.id);
        }
    }
    out
}

/// If none does, the first reason counts: it is about the chosen one.
fn first_that_opens<T>(ids: &[&str], mut open: impl FnMut(&str) -> Result<T>) -> Result<T> {
    let mut why = None;
    for id in ids {
        match open(id) {
            Ok(opened) => return Ok(opened),
            // No other one is allowed either.
            Err(e) if e.code == ErrorCode::PermissionDenied => return Err(e),
            Err(e) => {
                log::warn!("a microphone could not be opened: {:?}", e.code);
                why.get_or_insert(e);
            }
        }
    }
    Err(why.unwrap_or_else(|| {
        AppError::new(ErrorCode::DeviceUnavailable, "No microphone is connected.")
            .with_action("Connect a microphone, then try again.")
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devices() -> Vec<InputDevice> {
        let device = |id: &str, is_default| InputDevice {
            id: id.into(),
            name: id.into(),
            channels: 1,
            is_default,
        };
        vec![
            device(COMPUTER_SOUND, false),
            device("a", false),
            device("b", true),
            device("c", false),
        ]
    }

    fn source(id: &str) -> TrackSource {
        TrackSource {
            device_id: id.into(),
            separate_channels: false,
            participant: None,
        }
    }

    #[test]
    fn the_first_connected_microphone_of_the_settings_is_used() {
        let devices = devices();
        let wanted = [
            source(COMPUTER_SOUND),
            source("gone"),
            source("c"),
            source("a"),
        ];
        assert_eq!(in_turn(&wanted, &devices), ["c", "c", "b", "a"]);
        assert_eq!(in_turn(&wanted[..2], &devices), ["b", "b", "a", "c"]);
        assert_eq!(in_turn(&[], &devices[..2]), ["a", "a"]);
        assert!(in_turn(&wanted, &devices[..1]).is_empty());
    }

    #[test]
    fn another_microphone_is_taken_if_the_chosen_one_fails() {
        let devices = devices();
        let ids = in_turn(&[source("c")], &devices);
        let try_all = |works: &dyn Fn(&str, usize) -> bool, code: ErrorCode| {
            let mut tried = vec![];
            let result = first_that_opens(&ids, |id| {
                tried.push(id.to_owned());
                match works(id, tried.len()) {
                    true => Ok(id.to_owned()),
                    false => Err(AppError::new(code, format!("no {id}"))),
                }
            });
            (result, tried)
        };
        let gone = ErrorCode::DeviceUnavailable;
        assert_eq!(try_all(&|_, _| true, gone).1, ["c"]);
        assert_eq!(try_all(&|_, n| n == 2, gone).0.unwrap(), "c");
        assert_eq!(try_all(&|id, _| id != "c", gone).0.unwrap(), "b");
        assert_eq!(try_all(&|id, _| id == "a", gone).0.unwrap(), "a");
        let (result, tried) = try_all(&|_, _| false, gone);
        assert_eq!(tried, ["c", "c", "b", "a"]);
        assert_eq!(result.unwrap_err().message, "no c");
        let (result, tried) = try_all(&|_, _| false, ErrorCode::PermissionDenied);
        assert!(result.is_err() && tried.len() == 1);
        let none = first_that_opens(&[], |_| Ok(()));
        assert_eq!(none.unwrap_err().code, gone);
    }

    #[test]
    fn loudness_is_drawn_between_nothing_and_full() {
        assert_eq!(level(&[0; 800]), 0.0);
        assert_eq!(level(&[i16::MAX; 800]), 1.0);
        assert!((0.3..0.7).contains(&level(&[1000; 800])));
        assert_eq!(level(&[]), 0.0);
    }
}
