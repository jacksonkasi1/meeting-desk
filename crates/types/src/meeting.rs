use crate::AppError;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MeetingStatus {
    Recording,
    Queued,
    Processing,
    /// Transcribed with nothing flagged; waiting for a person to finish review.
    Ready,
    NeedsReview,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MeetingOrigin {
    Recorded,
    Imported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AudioState {
    Available,
    /// Key destroyed and files removed.
    Disposed,
    /// Disposal was attempted but could not be verified.
    DisposalFailed,
    /// A memory-only key was lost, so the audio cannot be decrypted.
    KeyLost,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Meeting {
    pub id: String,
    pub title: String,
    pub origin: MeetingOrigin,
    /// Imported file's name, never its path.
    pub source_name: Option<String>,
    #[ts(type = "number")]
    pub created_at_ms: i64,
    #[ts(type = "number")]
    pub duration_ms: i64,
    pub status: MeetingStatus,
    pub audio_state: AudioState,
    /// Whisper code such as "en", or null for automatic detection.
    pub language: Option<String>,
    pub expected_speakers: Option<u32>,
    pub speaker_count: u32,
    pub track_count: u32,
    /// Models used for the current transcript.
    pub speech_model: Option<String>,
    pub speaker_model: Option<String>,
    pub folder_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct MeetingQuery {
    /// Matches titles and transcript text.
    pub text: Option<String>,
    pub statuses: Vec<MeetingStatus>,
    #[ts(type = "number | null")]
    pub from_ms: Option<i64>,
    #[ts(type = "number | null")]
    pub to_ms: Option<i64>,
    /// Null for meetings in any folder or none.
    pub folder_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MeetingListItem {
    pub meeting: Meeting,
    pub job: Option<Job>,
    /// Transcript segments and pieces of the notes matching the query text.
    pub match_count: u32,
    pub match_excerpt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Track {
    pub id: String,
    pub index: u32,
    pub label: String,
    pub participant: Option<String>,
}

impl Track {
    /// Holds the other people on a call, never the person at the Mac.
    pub fn is_computer(&self) -> bool {
        self.label == crate::COMPUTER_SOUND_NAME
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum JobState {
    Queued,
    Preparing,
    Transcribing,
    IdentifyingSpeakers,
    Aligning,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

/// What a meeting in the queue waits for, when it is not the ones before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum JobWait {
    /// Somebody dictates, or did a moment ago, with a model on this Mac.
    Dictation,
    /// A meeting is being recorded.
    Recording,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Job {
    pub id: String,
    pub meeting_id: String,
    pub meeting_title: String,
    #[ts(type = "number")]
    pub audio_ms: i64,
    pub state: JobState,
    /// Work done in the current stage, 0 to 1. Null when not measurable.
    pub progress: Option<f32>,
    #[ts(type = "number")]
    pub elapsed_ms: i64,
    #[ts(type = "number | null")]
    pub remaining_ms: Option<i64>,
    pub attempt: u32,
    pub error: Option<AppError>,
    pub can_retry: bool,
    #[ts(type = "number")]
    pub created_at_ms: i64,
    /// Known only for the list of jobs, while it waits.
    pub waits_for: Option<JobWait>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Speaker {
    pub id: String,
    /// "Speaker 1" until a person renames it.
    pub name: String,
    pub renamed: bool,
    /// Index into the UI palette; stable for the life of the speaker.
    pub color: u32,
    pub segment_count: u32,
    #[ts(type = "number")]
    pub speech_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ReviewReason {
    /// Two or more people were speaking.
    Overlap,
    /// No diarized speaker clearly owns the words.
    UncertainSpeaker,
    /// The speech model reported low confidence.
    LowConfidence,
    /// Similar speech was heard on another microphone at the same time.
    PossibleDuplicate,
    /// Audio is missing next to this passage.
    AudioGap,
    /// Flagged by a person.
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Segment {
    pub id: String,
    pub track_index: u32,
    #[ts(type = "number")]
    pub start_ms: i64,
    #[ts(type = "number")]
    pub end_ms: i64,
    /// Null when the speaker could not be determined.
    pub speaker_id: Option<String>,
    /// The automatic assignment, kept after corrections.
    pub original_speaker_id: Option<String>,
    pub text: String,
    pub edited: bool,
    pub language: Option<String>,
    pub review: Vec<ReviewReason>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Transcript {
    pub meeting: Meeting,
    pub tracks: Vec<Track>,
    pub speakers: Vec<Speaker>,
    pub segments: Vec<Segment>,
    pub can_undo: bool,
}

/// A model that made a transcript. It may have been removed since.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsedModel {
    pub id: String,
    pub name: Option<String>,
}

/// The models behind one transcript.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UsedModels {
    /// None when it was not noted.
    pub speech: Option<UsedModel>,
    /// None when speakers were not told apart by voice.
    pub speaker: Option<UsedModel>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TranscriptVersionInfo {
    pub id: String,
    #[ts(type = "number")]
    pub at_ms: i64,
    pub label: String,
    pub is_original: bool,
    pub speaker_count: u32,
    pub segment_count: u32,
    pub models: UsedModels,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TranscriptVersion {
    pub id: String,
    #[ts(type = "number")]
    pub at_ms: i64,
    pub label: String,
    pub is_original: bool,
    pub speakers: Vec<Speaker>,
    pub segments: Vec<Segment>,
}
