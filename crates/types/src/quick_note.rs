//! Notes that belong to no meeting until a person adds them to one.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use ts_rs::TS;

#[derive(Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuickNoteInfo {
    pub id: String,
    /// The first line with text, or empty.
    pub title: String,
    #[ts(type = "number")]
    pub updated_at_ms: i64,
    pub meeting_id: Option<String>,
    /// The line that matches, when searching.
    pub excerpt: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuickNote {
    pub info: QuickNoteInfo,
    #[ts(type = "unknown")]
    pub doc: Option<Value>,
    pub revision: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuickNoteSaved {
    pub info: QuickNoteInfo,
    pub revision: u32,
}

#[derive(Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct QuickNoteVersionInfo {
    pub version: u32,
    #[ts(type = "number")]
    pub saved_at_ms: i64,
    pub excerpt: String,
}

// These never print what a person wrote.

impl fmt::Debug for QuickNoteInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "QuickNoteInfo({}, {} bytes)", self.id, self.title.len())
    }
}

impl fmt::Debug for QuickNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let empty = self.doc.is_none();
        write!(
            f,
            "QuickNote({:?}, {}, empty: {empty})",
            self.info, self.revision
        )
    }
}

impl fmt::Debug for QuickNoteVersionInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bytes = self.excerpt.len();
        write!(f, "QuickNoteVersionInfo({}, {bytes} bytes)", self.version)
    }
}

/// How a person left the window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct QuickDesk {
    pub open: Vec<String>,
    pub current: Option<String>,
    pub list_open: bool,
    pub formatting: bool,
    pub transforms: bool,
    /// 0 to 2.
    pub text_size: u8,
    /// The size when expanded, in points.
    pub large: Option<(u32, u32)>,
}

impl Default for QuickDesk {
    fn default() -> Self {
        Self {
            open: vec![],
            current: None,
            list_open: false,
            formatting: false,
            transforms: false,
            text_size: 1,
            large: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_text_holds_nothing_that_was_written() {
        let info = QuickNoteInfo {
            id: "n".into(),
            title: "secret".into(),
            updated_at_ms: 1,
            meeting_id: None,
            excerpt: Some("secret".into()),
        };
        let note = QuickNote {
            info: info.clone(),
            doc: Some(Value::String("secret".into())),
            revision: 1,
        };
        let saved = QuickNoteSaved { info, revision: 1 };
        let version = QuickNoteVersionInfo {
            version: 1,
            saved_at_ms: 1,
            excerpt: "secret".into(),
        };
        let text = format!("{note:?} {saved:?} {version:?}");
        assert!(text.contains("6 bytes") && !text.contains("secret"));
    }
}
