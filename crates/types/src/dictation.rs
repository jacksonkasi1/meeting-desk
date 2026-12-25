//! One entry of the history of dictations.

use crate::VoiceService;
use serde::Serialize;
use std::fmt;
use ts_rs::TS;

/// What came of looking for a corrected word after a dictation. Never the word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CorrectionLook {
    /// Terminals and password managers are left alone.
    NotHere,
    /// The app does not show us the text we typed.
    Unreadable,
    Unchanged,
    /// Something changed, but not a word to learn.
    NoWord,
    Offered,
}

/// How long each step of one dictation took. The first two count from its
/// start, the others each from the step before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DictationTimes {
    #[ts(type = "number")]
    pub at_ms: i64,
    /// None is the model on this Mac.
    pub service: Option<VoiceService>,
    pub ready_ms: Option<u32>,
    /// None without live words.
    pub first_words_ms: Option<u32>,
    pub last_words_ms: u32,
    pub writing_ms: u32,
    pub inserting_ms: u32,
    /// None while it looks, or if it does not.
    pub correction: Option<CorrectionLook>,
}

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
