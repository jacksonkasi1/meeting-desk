//! Organising meetings and finding out about them without opening them.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub meeting_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MeetingOverview {
    pub meeting_id: String,
    /// In the order they first speak.
    pub speakers: Vec<String>,
    /// How the summary begins, or the transcript without one; empty without both.
    pub opening: String,
    /// The opening is that of the summary.
    pub summarised: bool,
    /// Size of the encrypted audio.
    #[ts(type = "number")]
    pub audio_bytes: u64,
    pub audio_available: bool,
    /// The folder of encrypted audio. Null once it is gone, or while its
    /// drive is not connected.
    pub audio_path: Option<String>,
}
