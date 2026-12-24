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

/// The notes as one rich text. `doc` is a document of the editor (Tiptap
/// JSON) of the kinds listed in docs/notes.md, which the store enforces.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NotesDocument {
    pub meeting_id: String,
    /// Null when nothing was written.
    #[ts(type = "unknown")]
    pub doc: Option<serde_json::Value>,
}

/// A picture or file kept with the notes, before the document names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum NoteFile {
    Picture {
        id: String,
        width: u32,
        height: u32,
    },
    Document {
        id: String,
        name: String,
        #[ts(type = "number")]
        bytes: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DroppedKind {
    /// Sound, or a video with sound.
    Audio,
    Picture,
    Document,
    Link,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DroppedItem {
    pub kind: DroppedKind,
    pub name: String,
    /// The path, or the address of a link.
    pub path: String,
}

/// What a person dropped on the window, and where (CSS pixels).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Dropped {
    pub items: Vec<DroppedItem>,
    pub x: f64,
    pub y: f64,
}

/// Files over the window. Null once they have left.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Dragged {
    /// The kinds among them, each once.
    pub kinds: Vec<DroppedKind>,
    pub x: f64,
    pub y: f64,
}
