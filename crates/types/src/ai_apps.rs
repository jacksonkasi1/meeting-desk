//! Other AI apps on this Mac that may read the meetings.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a person allows them. Both are off until switched on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct AiAppsAccess {
    pub read: bool,
    /// Means nothing without `read`.
    pub change: bool,
}

impl AiAppsAccess {
    /// Switching reading off also takes back changing, so that it does not
    /// return unnoticed.
    pub fn checked(self) -> Self {
        Self {
            read: self.read,
            change: self.read && self.change,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConnectedAiApp {
    pub id: u32,
    /// What the app calls itself. Nobody has checked it. Null if it did not
    /// say.
    pub name: Option<String>,
    #[ts(type = "number")]
    pub since_ms: i64,
}

/// What a person needs to connect an app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AiAppsInfo {
    /// JSON for the settings of an AI app.
    pub configuration: String,
    /// Adds it to Claude Code in Terminal.
    pub command: String,
    pub connected: Vec<ConnectedAiApp>,
}
