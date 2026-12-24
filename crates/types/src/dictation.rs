//! One entry of the history of dictations.

use serde::Serialize;
use std::fmt;
use ts_rs::TS;

#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Dictation {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub created_at_ms: i64,
    /// The app it was for.
    pub app: Option<String>,
    pub text: String,
    /// Before it was improved. Null if it is the same.
    pub spoken: Option<String>,
}

/// Never shows what was dictated, or where.
impl fmt::Debug for Dictation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Dictation({}, {} bytes)", self.id, self.text.len())
    }
}
