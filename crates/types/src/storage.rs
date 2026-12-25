use crate::ModelPurpose;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What takes space on this Mac, for the storage page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StorageReport {
    /// Of the disk that holds the recordings.
    #[ts(type = "number")]
    pub disk_bytes: u64,
    #[ts(type = "number")]
    pub free_bytes: u64,
    pub audio: StoredAudio,
    pub text: StoredText,
    pub trash: StoredTrash,
    pub index: SearchIndex,
    /// Every installed model, largest first.
    pub models: Vec<StoredModel>,
}

/// Recordings outside the Trash.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoredAudio {
    #[ts(type = "number")]
    pub bytes: u64,
    /// Meetings whose recording can be deleted: they have a transcript.
    pub meetings: u32,
    /// Meetings without a transcript, or being worked on. Their recording is
    /// the only record of what was said, so it is kept.
    pub kept: u32,
}

/// Transcripts, summaries, notes with their files, and conversations.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoredText {
    #[ts(type = "number")]
    pub bytes: u64,
    /// Meetings that can go to the Trash now.
    pub meetings: u32,
    pub quick_notes: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoredTrash {
    /// Of the recordings in it.
    #[ts(type = "number")]
    pub bytes: u64,
    pub meetings: u32,
}

/// The index for searching by meaning.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SearchIndex {
    #[ts(type = "number")]
    pub bytes: u64,
    /// Meetings that are in it.
    pub indexed: u32,
    /// Meetings with something to find.
    pub meetings: u32,
    pub state: SearchIndexState,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SearchIndexState {
    /// Turned off in the settings.
    #[default]
    Off,
    /// The search model is not installed.
    NoModel,
    /// Some meetings are still missing. It goes on when the Mac has time.
    Building,
    Ready,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoredModel {
    pub id: String,
    pub name: String,
    pub purpose: ModelPurpose,
    #[ts(type = "number")]
    pub bytes: u64,
    /// Chosen in AI Models.
    pub active: bool,
}

/// What a person can clean at once. A model has its own command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum StorageKind {
    /// Destroys the recordings that have a transcript. Final.
    Audio,
    /// Moves every meeting to the Trash.
    Meetings,
    /// Deletes everything in the Trash. Final.
    Trash,
    /// Deletes the index and turns searching by meaning off.
    Index,
}

/// What came of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Cleaned {
    pub done: u32,
    /// Those in use at that moment, or that failed.
    pub left: u32,
}
