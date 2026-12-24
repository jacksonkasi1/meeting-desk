//! Noticing a call in another app. See docs/calls.md.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct CallReminders {
    /// Offer to record when a call begins.
    pub offer: bool,
    /// Ask whether to stop when the recorded call ends.
    pub ask_to_stop: bool,
    /// Stop shortly after asking, unless a person wants to go on.
    pub stop_unasked: bool,
}

impl Default for CallReminders {
    fn default() -> Self {
        Self {
            offer: true,
            ask_to_stop: true,
            stop_unasked: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CallQuestion {
    Record,
    Stop,
}

/// A question about a call. At most one is open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CallNotice {
    pub id: u32,
    pub question: CallQuestion,
    /// From our own list of call apps, such as "Zoom".
    pub app: String,
    /// Its own icon as a data address, if it could be read.
    pub icon: Option<String>,
    /// An offer that was shown long enough. It waits where the person looks
    /// for it, until the call ends.
    pub quiet: bool,
    /// Without an answer the recording stops soon.
    pub stops_soon: bool,
}
