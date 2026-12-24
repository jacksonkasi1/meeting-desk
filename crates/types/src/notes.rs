//! What a person writes about a meeting: text, links and pictures.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One piece of the notes, in reading order. Links are part of the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum NoteBlock {
    Text { text: String },
    Picture { id: String, width: u32, height: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MeetingNotes {
    pub meeting_id: String,
    /// Empty when nothing was written.
    pub blocks: Vec<NoteBlock>,
}
