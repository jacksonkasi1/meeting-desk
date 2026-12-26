//! Domain types shared by every Meeting Desk crate and, through ts-rs, the
//! TypeScript frontend. This crate has no I/O.
//!
//! Units: `*_at_ms` is Unix epoch milliseconds; every other `*_ms` is an
//! offset on the meeting timeline, which excludes paused time.

pub mod ai_apps;
pub mod assistant;
pub mod audio;
pub mod calendar;
pub mod calls;
pub mod dictation;
pub mod dictionary;
pub mod error;
pub mod floating;
pub mod library;
pub mod meeting;
pub mod model;
pub mod notes;
pub mod online;
pub mod provider;
pub mod quick_note;
pub mod rewrite;
pub mod settings;
pub mod storage;
pub mod summary;
pub mod voice_shortcut;
pub mod writing;

pub use ai_apps::*;
pub use assistant::*;
pub use audio::*;
pub use calendar::*;
pub use calls::*;
pub use dictation::*;
pub use dictionary::*;
pub use error::*;
pub use floating::*;
pub use library::*;
pub use meeting::*;
pub use model::*;
pub use notes::*;
pub use online::*;
pub use provider::*;
pub use quick_note::*;
pub use rewrite::*;
pub use settings::*;
pub use storage::*;
pub use summary::*;
pub use voice_shortcut::*;
pub use writing::*;

/// All pipeline audio is 16 kHz mono signed 16-bit PCM, the input rate of the
/// speech and speaker models.
pub const SAMPLE_RATE: u32 = 16_000;
