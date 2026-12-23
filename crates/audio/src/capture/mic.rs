//! The seam between capture and a microphone. Tests substitute a fake.

use handy_recorder::{Channels, Error, Recorder, RecorderConfig};
use md_types::{AppError, MicPermission, Result, SAMPLE_RATE};

use super::device::DeviceSink;
use crate::devices::{app_error, display_name, permission_error};

/// 50 ms: twenty level updates a second.
pub const CHUNK_FRAMES: usize = SAMPLE_RATE as usize / 20;

pub type FailureHandler = Box<dyn FnOnce(AppError) + Send>;

/// A microphone that can be opened again after it fails.
pub trait Microphone: Send {
    /// `on_failure` runs at most once, on another thread.
    fn open(&self, on_failure: FailureHandler) -> Result<Box<dyn OpenMic>>;
}

pub struct MicInfo {
    pub name: String,
    pub channels: u16,
}

pub trait OpenMic: Send {
    fn info(&self) -> MicInfo;
    fn start(&mut self, sink: DeviceSink) -> Result<()>;
    /// Delivers what is still buffered, then closes. Returns frames lost
    /// before delivery, at the pipeline rate. Bounded in time.
    fn finish(self: Box<Self>) -> u64;
}

/// A device identified by its stable id. Opening never falls back to another.
pub struct DeviceMic {
    pub id: String,
}

impl Microphone for DeviceMic {
    fn open(&self, on_failure: FailureHandler) -> Result<Box<dyn OpenMic>> {
        // An undecided permission would record silence behind the prompt.
        if crate::mic_permission() != MicPermission::Granted {
            return Err(permission_error());
        }
        let config = config(Some(self.id.clone()));
        let recorder = Recorder::open_with_failure_handler(config, move |error: Error| {
            on_failure(app_error(&error));
        })
        .map_err(|e| app_error(&e))?;
        Ok(Box::new(recorder))
    }
}

pub fn config(device: Option<String>) -> RecorderConfig {
    RecorderConfig {
        device,
        sample_rate: Some(SAMPLE_RATE),
        channels: Channels::All,
        frames_per_chunk: Some(CHUNK_FRAMES),
        take_headset: false,
    }
}

impl OpenMic for Recorder<DeviceSink> {
    fn info(&self) -> MicInfo {
        let info = Recorder::info(self);
        MicInfo {
            name: display_name(&info.device.name, info.device.occurrence),
            channels: info.format.channels,
        }
    }

    fn start(&mut self, sink: DeviceSink) -> Result<()> {
        Recorder::start(self, sink).map_err(|e| app_error(&e.error))
    }

    fn finish(self: Box<Self>) -> u64 {
        let rate = u64::from(Recorder::info(&self).device_format.sample_rate);
        let dropped = match self.stop() {
            Ok(stopped) => stopped.dropped_frames,
            Err(error) => {
                log::warn!("a microphone did not stop cleanly: {:?}", error.kind());
                0
            }
        };
        if let Err(error) = (*self).close() {
            log::warn!("a microphone did not close cleanly: {:?}", error.kind());
        }
        dropped * u64::from(SAMPLE_RATE) / rate.max(1)
    }
}
