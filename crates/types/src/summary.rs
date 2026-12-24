//! Summaries, and changes to the library that a person asked for in words.

use crate::{AppError, UsedModel};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActionItem {
    pub text: String,
    /// Who should do it, as named in the transcript. Null when nobody was.
    pub owner: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Summary {
    /// A few plain sentences.
    pub overview: String,
    pub key_points: Vec<String>,
    pub decisions: Vec<String>,
    pub actions: Vec<ActionItem>,
    #[ts(type = "number")]
    pub at_ms: i64,
    pub model: UsedModel,
    /// The transcript has changed since.
    pub outdated: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum SummaryState {
    /// Nothing is being written. There may still be a summary.
    Idle,
    Waiting,
    #[serde(rename_all = "camelCase")]
    Writing {
        /// 0 to 1. Null when not measurable.
        progress: Option<f32>,
    },
    Failed {
        error: AppError,
    },
}

/// A summary being rewritten stays readable until the new one is saved.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MeetingSummary {
    pub meeting_id: String,
    pub state: SummaryState,
    pub summary: Option<Summary>,
}

/// The summary as one rich text, which a person can change. The same kinds of
/// blocks as the notes, without pictures and files; see docs/notes.md.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SummaryDocument {
    pub meeting_id: String,
    /// Null when there is no summary.
    #[ts(type = "unknown")]
    pub doc: Option<serde_json::Value>,
    /// Changed since a model wrote it.
    pub edited: bool,
    /// Names what was read, for saving over exactly that.
    #[ts(type = "number")]
    pub revision: i64,
    /// Earlier ones that can be brought back, newest first.
    pub versions: Vec<SummaryVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SummaryVersion {
    #[ts(type = "number")]
    pub id: i64,
    /// When it was written, or last changed by a person.
    #[ts(type = "number")]
    pub at_ms: i64,
    pub edited: bool,
    /// Its first words.
    pub opening: String,
}

/// What became of a summary that a person changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SummarySaved {
    #[ts(type = "number")]
    pub revision: i64,
    /// The summary had been replaced meanwhile. That one stays, and what was
    /// sent is among the versions.
    pub replaced: bool,
}

/// Meetings that were never summarised, such as those from before there were
/// summaries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SummaryBacklog {
    /// They could be summarised, and nobody has asked for it yet.
    pub missing: u32,
    /// Still to be written since a person asked for all of them.
    pub waiting: u32,
}

/// One meeting to rename, move, or both. Null leaves that part alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LibraryChange {
    pub meeting_id: String,
    pub current_title: String,
    pub current_folder: Option<String>,
    pub new_title: Option<String>,
    /// A folder's name. It is created if there is none called that.
    pub new_folder: Option<String>,
}

/// What a request would do. Nothing changes until a person applies it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LibraryPlan {
    pub changes: Vec<LibraryChange>,
}
