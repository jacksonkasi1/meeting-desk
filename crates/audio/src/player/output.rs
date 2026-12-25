//! Where the sound goes: the Mac's output, or nowhere at all for a test.

use std::{
    any::Any,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    SampleFormat,
};
use md_types::{AppError, ErrorCode, Result, SAMPLE_RATE};

use super::tap::Tap;

/// Something that pulls sound from a tap until what it returned is dropped.
/// Opened and dropped on the player's own thread.
pub trait Output: Send + Sync {
    fn open(&self, tap: Tap) -> Result<Box<dyn Any>>;
}

pub(super) fn unavailable() -> AppError {
    AppError::new(ErrorCode::DeviceUnavailable, "Audio could not be played.")
        .with_action("Check the sound output in System Settings.")
}

/// The default sound output of the Mac.
pub struct Speakers;

impl Output for Speakers {
    fn open(&self, mut tap: Tap) -> Result<Box<dyn Any>> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(unavailable)?;
        let supported = device.default_output_config().map_err(|_| unavailable())?;
        if supported.sample_format() != SampleFormat::F32 {
            return Err(unavailable());
        }
        let config = supported.config();
        let (channels, rate) = (usize::from(config.channels), config.sample_rate);
        let lost = tap.lost();
        let stream = device
            .build_output_stream::<f32, _, _>(
                config,
                move |out, _| tap.fill(out, channels, rate),
                move |_| lost(),
                Some(Duration::from_secs(5)),
            )
            .map_err(|_| unavailable())?;
        stream.play().map_err(|_| unavailable())?;
        Ok(Box::new(stream))
    }
}

/// An output that makes no sound. Whoever holds it pulls the samples by hand,
/// which is how the player is tested.
#[derive(Clone, Default)]
pub struct Quiet(Arc<Mutex<Option<Tap>>>);

struct Open(Quiet);

impl Quiet {
    /// The next samples at 16 kHz as an output would get them, or nothing
    /// while no sound is being sent.
    pub fn hear(&self, count: usize) -> Option<Vec<f32>> {
        let mut tap = self.tap();
        let mut out = vec![0.0; count];
        tap.as_mut()?.fill(&mut out, 1, SAMPLE_RATE);
        Some(out)
    }

    pub fn is_open(&self) -> bool {
        self.tap().is_some()
    }

    fn tap(&self) -> std::sync::MutexGuard<'_, Option<Tap>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Output for Quiet {
    fn open(&self, tap: Tap) -> Result<Box<dyn Any>> {
        *self.tap() = Some(tap);
        Ok(Box::new(Open(self.clone())))
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        *self.0.tap() = None;
    }
}
