//! Domain types shared by every Meeting Desk crate and, through ts-rs, the
//! TypeScript frontend. This crate has no I/O.
//!
//! Units: `*_at_ms` is Unix epoch milliseconds; every other `*_ms` is an
//! offset on the meeting timeline, which excludes paused time.

pub mod assistant;
pub mod audio;
pub mod error;
pub mod library;
pub mod meeting;
pub mod model;
pub mod notes;
pub mod provider;
pub mod settings;
pub mod summary;

pub use assistant::*;
pub use audio::*;
pub use error::*;
pub use library::*;
pub use meeting::*;
pub use model::*;
pub use notes::*;
pub use provider::*;
pub use settings::*;
pub use summary::*;

/// All pipeline audio is 16 kHz mono signed 16-bit PCM, the input rate of the
/// speech and speaker models.
pub const SAMPLE_RATE: u32 = 16_000;
