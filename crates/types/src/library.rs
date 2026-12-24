//! Organising meetings and finding out about them without opening them.

use crate::Meeting;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The pictures a folder can have.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FolderIcon {
    #[default]
    Folder,
    Star,
    Heart,
    Flag,
    Bookmark,
    Briefcase,
    Users,
    Handshake,
    Message,
    Video,
    Calendar,
    Clock,
    Target,
    Lightbulb,
    Rocket,
    Code,
    Palette,
    Megaphone,
    Graduation,
    Book,
    Flask,
    Coffee,
    House,
    Plane,
}

/// The colours a folder can have.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FolderColor {
    #[default]
    Gray,
    Purple,
    Blue,
    Teal,
    Green,
    Yellow,
    Orange,
    Red,
    Pink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub meeting_count: u32,
    pub icon: FolderIcon,
    pub color: FolderColor,
}

/// A meeting in the Trash.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TrashedMeeting {
    pub meeting: Meeting,
    #[ts(type = "number")]
    pub trashed_at_ms: i64,
    /// Begun days until it is deleted for good. 0 when that is due.
    pub days_left: u32,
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
