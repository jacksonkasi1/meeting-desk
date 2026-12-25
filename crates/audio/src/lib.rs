//! Microphone capture, the meeting timeline, file decoding and playback.
//!
//! Audio leaves this crate only as bounded 16 kHz mono [`md_types::PcmBlock`]s
//! handed to a [`md_types::BlockWriter`]. Nothing here writes to disk, and
//! nothing here logs device names, paths or samples. See
//! `docs/audio-pipeline.md`.

mod capture;
mod clock;
#[cfg(target_os = "macos")]
mod computer;
mod decode;
mod devices;
mod drift;
#[cfg(target_os = "macos")]
mod hush;
mod level;
#[cfg(target_os = "macos")]
mod listeners;
mod pcm;
mod permission;
#[cfg(target_os = "macos")]
mod player;

pub use capture::{Capture, CaptureConfig, CaptureReport, CaptureTrack};
#[cfg(target_os = "macos")]
pub use computer::{computer_permission, request_computer_permission};
pub use decode::decode_file;
pub use devices::input_devices;
#[cfg(target_os = "macos")]
pub use hush::Hush;
#[cfg(target_os = "macos")]
pub use listeners::microphone_users;
pub use permission::{mic_permission, request_mic_permission};
#[cfg(target_os = "macos")]
pub use player::{Heard, Listener, Output, Player, Quiet, Sound, Start, Tap, AHEAD_MS};
