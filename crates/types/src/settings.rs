use crate::{
    AiAppsAccess, CallReminders, DictionaryWord, FloatingSettings, OnlineSettings, TrackSource,
    VoiceShortcut, WritingSettings,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Appearance {
    System,
    Light,
    Dark,
}

/// When application-managed audio is destroyed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RetentionPolicy {
    /// As soon as the saved transcript is validated.
    AfterTranscription,
    /// When a person marks the review finished.
    AfterReview,
    AfterSevenDays,
    AfterThirtyDays,
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RecoveryPolicy {
    /// Audio key wrapped by a Keychain key; survives a crash.
    Recoverable,
    /// Audio key only in memory; a crash or quit makes the audio unreadable.
    MemoryOnly,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Settings {
    pub appearance: Appearance,
    pub start_at_login: bool,
    /// Closing the window keeps the app in the menu bar.
    pub close_to_menu_bar: bool,
    pub default_language: Option<String>,
    /// Languages automatic detection may choose. Empty means all.
    pub candidate_languages: Vec<String>,
    /// Last used microphones.
    pub sources: Vec<TrackSource>,
    /// Also record what the Mac plays: the other people on a call.
    pub computer_sound: bool,
    pub speech_model: String,
    pub speaker_model: String,
    pub summary_model: String,
    pub search_model: String,
    /// Keep an index that finds passages by what they mean, not only by their
    /// words. Needs the search model.
    pub search_by_meaning: bool,
    /// Summarise each meeting once its transcript is ready.
    pub auto_summary: bool,
    /// Name meetings after what was said. A title a person typed always stays.
    pub auto_title: bool,
    pub hardware_acceleration: bool,
    /// Seconds an idle model stays loaded.
    pub idle_unload_seconds: u32,
    pub process_while_recording: bool,
    /// Show words during a recording. The full pass afterwards replaces them.
    pub live_transcript: bool,
    /// 1 or 2.
    pub max_concurrent_jobs: u32,
    pub retention: RetentionPolicy,
    pub recovery: RecoveryPolicy,
    /// Delete transcripts after this many days. Null keeps them.
    pub transcript_retention_days: Option<u32>,
    /// Refuse every network request, including model downloads.
    pub block_network: bool,
    /// Null uses the application's data folder.
    pub storage_path: Option<String>,
    pub floating: FloatingSettings,
    /// For dictated words, wherever they go.
    pub writing: WritingSettings,
    /// The user's own words, for dictation and new transcripts.
    pub dictionary: Vec<DictionaryWord>,
    /// Texts written in place of a few spoken words.
    pub voice_shortcuts: Vec<VoiceShortcut>,
    /// Offer a corrected word for the dictionary: in our own transcripts, and
    /// in the text field a dictation was just typed into.
    pub learn_words: bool,
    /// Also correct dictated words that are only similar to a word of the
    /// dictionary or to one of its examples.
    pub match_similar_words: bool,
    /// Keep what was dictated, encrypted, for a limited time.
    pub dictation_history: bool,
    pub call_reminders: CallReminders,
    pub ai_apps: AiAppsAccess,
    pub online: OnlineSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::System,
            start_at_login: false,
            close_to_menu_bar: true,
            default_language: None,
            candidate_languages: vec![],
            sources: vec![],
            computer_sound: true,
            speech_model: "whisper-large-v3".into(),
            speaker_model: "pyannote-segmentation-3.0-wespeaker".into(),
            summary_model: "gemma-4-12b".into(),
            search_model: "embeddinggemma-300m".into(),
            search_by_meaning: true,
            auto_summary: true,
            auto_title: true,
            hardware_acceleration: true,
            idle_unload_seconds: 60,
            process_while_recording: true,
            live_transcript: true,
            max_concurrent_jobs: 1,
            retention: RetentionPolicy::AfterReview,
            recovery: RecoveryPolicy::Recoverable,
            transcript_retention_days: None,
            block_network: false,
            storage_path: None,
            floating: FloatingSettings::default(),
            writing: WritingSettings::default(),
            dictionary: vec![],
            voice_shortcuts: vec![],
            learn_words: true,
            match_similar_words: false,
            dictation_history: false,
            call_reminders: CallReminders::default(),
            ai_apps: AiAppsAccess::default(),
            online: OnlineSettings::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemInfo {
    pub app_version: String,
    pub chip: String,
    #[ts(type = "number")]
    pub memory_bytes: u64,
    /// Settings recommended for this Mac, in plain language.
    pub recommended_speech_model: String,
    /// Whether this Mac is powerful enough to transcribe during a recording.
    pub live_transcript_supported: bool,
    pub storage_path: String,
    pub storage_available: bool,
    #[ts(type = "number")]
    pub free_bytes: u64,
    #[ts(type = "number")]
    pub audio_bytes: u64,
    #[ts(type = "number")]
    pub model_bytes: u64,
    #[ts(type = "number")]
    pub database_bytes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_of_an_older_version_load_with_the_defaults() {
        let old = r#"{"autoTitle":false,"floating":{"show":false},"writing":{"format":false}}"#;
        let old: Settings = serde_json::from_str(old).unwrap();
        assert!(old.learn_words && !old.dictation_history && old.voice_shortcuts.is_empty());
        assert!(old.floating.paste_last.is_none() && old.floating.rewrite.is_none());
        assert!(!old.floating.show && old.floating.dictate.is_some());
        let writing = old.writing;
        assert!(!writing.format && writing.symbols && !writing.send_by_voice);
        assert!(writing.app_styles.is_empty());
    }
}
