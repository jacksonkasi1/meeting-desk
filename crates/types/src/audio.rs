use crate::{AppError, Result};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zeroize::Zeroizing;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InputDevice {
    pub id: String,
    pub name: String,
    pub channels: u16,
    pub is_default: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MicPermission {
    Granted,
    Denied,
    NotDetermined,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrackSource {
    pub device_id: String,
    /// One track per input channel, for audio interfaces. Otherwise the
    /// device's channels are averaged into a single track.
    pub separate_channels: bool,
    /// Set only when one participant uses this microphone alone.
    pub participant: Option<String>,
}

/// The `device_id` of everything the Mac plays, such as the other people on a
/// call.
pub const COMPUTER_SOUND: &str = "computer-sound";
/// How its track is labelled.
pub const COMPUTER_SOUND_NAME: &str = "Computer sound";

impl TrackSource {
    pub fn is_computer(&self) -> bool {
        self.device_id == COMPUTER_SOUND
    }

    pub fn computer() -> Self {
        Self {
            device_id: COMPUTER_SOUND.into(),
            separate_channels: false,
            participant: None,
        }
    }
}

/// Levels are measured from captured samples, in dBFS, floored at -90.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrackLevel {
    /// Track index while recording; position in the request while testing.
    pub index: u32,
    pub label: String,
    pub rms_db: f32,
    pub peak_db: f32,
    pub clipping: bool,
    pub silent: bool,
    pub connected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RecordingPhase {
    Recording,
    Paused,
    Stopping,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecordingStatus {
    pub meeting_id: String,
    pub title: String,
    /// None means the language is recognised automatically.
    pub language: Option<String>,
    /// The microphones in use now.
    pub sources: Vec<TrackSource>,
    pub phase: RecordingPhase,
    /// The microphones record silence until this is taken back. The sound of
    /// the Mac is recorded as before, and the time goes on.
    pub muted: bool,
    #[ts(type = "number")]
    pub elapsed_ms: i64,
    pub levels: Vec<TrackLevel>,
    /// Encrypted blocks durably on disk, all tracks.
    pub blocks_written: u32,
    #[ts(type = "number")]
    pub free_bytes: u64,
    /// Plain-language problems the user should see now.
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LiveState {
    /// The speech model is loading.
    Starting,
    On,
    /// This Mac cannot keep up, so some speech is missing from the preview.
    Behind,
    /// Not available for this recording; `message` says why.
    Off,
}

/// Who seems to be speaking, worked out while recording. It may be wrong and
/// can change later, so it is never shown as certain. The full pass afterwards
/// decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum LiveSpeaker {
    /// Heard by the microphone while the other side of a call is recorded too.
    You,
    /// On the other side of the call. Which of the people is not known.
    Others,
    /// A voice that differs from the others, numbered from 1 as they appear.
    Voice { number: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LiveLine {
    pub id: u32,
    #[ts(type = "number")]
    pub start_ms: i64,
    pub text: String,
    /// False while the sentence is still being spoken and may change.
    pub settled: bool,
    /// None when it cannot be told apart. A settled line can still get
    /// another speaker once more was heard; it is then sent again.
    pub speaker: Option<LiveSpeaker>,
}

/// A preview of what is being said. Its lines are kept, encrypted, until the
/// transcript of the meeting is written.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LiveTranscript {
    pub meeting_id: String,
    pub state: LiveState,
    pub message: Option<String>,
    /// In an event, only lines that are new or changed (match them by `id`).
    pub lines: Vec<LiveLine>,
}

/// One contiguous run of 16 kHz mono samples on the meeting timeline.
/// `end_ms - start_ms` may differ slightly from the sample count when the
/// device clock drifts; readers map samples linearly between the two.
pub struct PcmBlock {
    pub start_us: i64,
    pub end_us: i64,
    /// Audio is missing between the previous block and this one.
    pub gap_before: bool,
    pub samples: Zeroizing<Vec<i16>>,
}

/// Where captured or decoded audio goes. Implemented by the encrypted store.
/// One writer per track; a returned error must stop that recording.
pub trait BlockWriter: Send {
    /// Encrypts and durably stores the block before returning.
    fn write(&mut self, block: PcmBlock) -> Result<()>;

    /// The same audio a moment after it was captured, for a live preview.
    /// Called on the writing thread, so it must return at once.
    fn preview(&mut self, _start_us: i64, _samples: &[i16]) {}
}

/// Shared cancellation flag.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl CancelToken {
    pub fn cancel(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Acquire)
    }
    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            Err(AppError::cancelled())
        } else {
            Ok(())
        }
    }
}

/// What is being played of a meeting, and how far it is. Sent when it changes,
/// and a few times a second while it plays; the page counts on by itself in
/// between.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Playback {
    pub meeting_id: String,
    /// The one passage that is played, or null for the whole meeting.
    pub passage_id: Option<String>,
    pub playing: bool,
    #[ts(type = "number")]
    pub position_ms: i64,
    /// Of the whole meeting.
    #[ts(type = "number")]
    pub duration_ms: i64,
    /// 1 is as it was spoken.
    pub speed: f32,
    /// It played to its end.
    pub ended: bool,
    /// Part of the sound could not be read and is played as silence.
    pub holes: bool,
}
