//! Microphone capture, the meeting timeline, file decoding and playback.
//!
//! Audio leaves this crate only as bounded 16 kHz mono [`md_types::PcmBlock`]s
//! handed to a [`md_types::BlockWriter`]. Nothing here writes to disk, and
//! nothing here logs device names, paths or samples. See
//! `docs/audio-pipeline.md`.

mod capture;
mod clock;
mod decode;
mod devices;
mod drift;
mod level;
mod pcm;
mod permission;
#[cfg(target_os = "macos")]
mod player;

pub use capture::{Capture, CaptureConfig, CaptureReport, CaptureTrack};
pub use decode::decode_file;
pub use devices::input_devices;
pub use permission::{mic_permission, request_mic_permission};
#[cfg(target_os = "macos")]
pub use player::Player;
