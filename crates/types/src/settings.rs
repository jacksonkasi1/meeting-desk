use crate::{
    AiAppsAccess, CallReminders, DictionaryWord, FloatingSettings, OnlineSettings, Shortcut,
    TrackSource, TypingCheck, VoiceShortcut, WritingMemory, WritingSettings,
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
    /// How this person writes, for new versions of a text. Off at first.
    pub writing_memory: WritingMemory,
    /// Spelling and grammar of what is typed in other apps. Off at first.
    pub typing_check: TypingCheck,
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
    /// Keep what was dictated, encrypted, for a limited time. On for a new
    /// person; see [`Settings::from_saved`] for everybody else.
    pub dictation_history: bool,
    pub call_reminders: CallReminders,
    /// Show the events of the Calendar of this Mac beside the meetings. Off
    /// until a person asks for it. They are read when a day is shown and
    /// never kept.
    pub mac_calendar: bool,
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
            writing_memory: WritingMemory::default(),
            typing_check: TypingCheck::default(),
            dictionary: vec![],
            voice_shortcuts: vec![],
            learn_words: true,
            match_similar_words: false,
            dictation_history: true,
            call_reminders: CallReminders::default(),
            mac_calendar: false,
            ai_apps: AiAppsAccess::default(),
            online: OnlineSettings::default(),
        }
    }
}

impl Settings {
    /// Reads settings as they were saved, by this version or an earlier one.
    /// Every version saves all it knows, so what is missing was never asked.
    ///
    /// - The history of dictations used to be off, and a saved "off" does not
    ///   say whether a person chose it. It is on only where it was saved as
    ///   on; the page of the dictations offers it to the others.
    /// - Pasting the last dictation used to have no key. It gets one once,
    ///   see [`FloatingSettings::give_paste_last`].
    pub fn from_saved(text: &str) -> serde_json::Result<Self> {
        let saved: serde_json::Value = serde_json::from_str(text)?;
        let knows_history = saved.get("dictationHistory").is_some();
        let gave_key = saved.pointer("/floating/pasteLastGiven").is_some();
        // Without any of them, those of a new person are right.
        let has_floating = saved.get("floating").is_some();
        let own_key = saved.pointer("/floating/pasteLast").cloned();
        let knows_improve = saved.pointer("/floating/improve").is_some();
        let mut settings: Settings = serde_json::from_value(saved)?;
        if !knows_history {
            settings.dictation_history = false;
        }
        if has_floating && !gave_key {
            let own = own_key.and_then(|key| serde_json::from_value::<Shortcut>(key).ok());
            settings.floating.give_paste_last(own);
        }
        if !knows_improve {
            settings.floating.give_improve();
        }
        Ok(settings)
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
    use crate::ModifierKey;

    fn option(code: u16) -> Option<Shortcut> {
        Some(Shortcut::Keys {
            modifiers: vec![ModifierKey::Option],
            code,
        })
    }

    #[test]
    fn settings_of_an_older_version_load_with_the_defaults() {
        let old = r#"{"autoTitle":false,"floating":{"show":false},"writing":{"format":false}}"#;
        let old = Settings::from_saved(old).unwrap();
        assert!(old.learn_words && !old.dictation_history && old.voice_shortcuts.is_empty());
        assert!(!old.mac_calendar && !Settings::default().mac_calendar);
        assert!(old.floating.rewrite.is_none());
        assert!(!old.floating.show && old.floating.dictate.is_some());
        let writing = old.writing;
        assert!(!writing.format && writing.symbols && !writing.send_by_voice);
        assert!(writing.app_styles.is_empty());
    }

    #[test]
    fn a_new_person_keeps_their_dictations_and_can_paste_the_last() {
        let new = Settings::default();
        assert!(new.dictation_history);
        assert_eq!(new.floating.paste_last, option(9));
        assert!(new.floating.paste_last_given);
        // Saved before the floating button existed: nothing of theirs to keep.
        assert_eq!(Settings::from_saved("{}").unwrap().floating, new.floating);
    }

    #[test]
    fn the_history_is_never_turned_on_for_somebody_who_was_here_before() {
        let history = |saved| Settings::from_saved(saved).unwrap().dictation_history;
        // Saved before there was a history, with the old default, or by choice.
        assert!(!history(r#"{"autoTitle":true}"#));
        assert!(!history(r#"{"dictationHistory":false}"#));
        assert!(history(r#"{"dictationHistory":true}"#));
        let now = serde_json::to_string(&Settings::default()).unwrap();
        assert!(history(&now));
    }

    #[test]
    fn pasting_the_last_dictation_gets_its_key_once() {
        let paste = |saved| Settings::from_saved(saved).unwrap().floating;
        let old = paste(r#"{"floating":{"show":true,"pasteLast":null}}"#);
        assert_eq!(old.paste_last, option(9));
        assert!(old.paste_last_given);

        // Saved again, the key can be taken away for good.
        let floating = FloatingSettings {
            paste_last: None,
            ..old
        };
        let removed = Settings {
            floating,
            ..Settings::default()
        };
        let removed = serde_json::to_string(&removed).unwrap();
        assert_eq!(paste(&removed).paste_last, None);

        let own = r#"{"floating":{"pasteLast":{"kind":"keys","modifiers":["control"],"code":9}}}"#;
        let own = paste(own).paste_last;
        assert!(
            matches!(own, Some(Shortcut::Keys { ref modifiers, .. }) if modifiers == &[ModifierKey::Control])
        );
    }

    #[test]
    fn a_key_somebody_uses_already_is_not_taken_from_them() {
        let taken = r#"{"floating":{"pasteLast":null,
            "notetaker":{"kind":"keys","modifiers":["option"],"code":9}}}"#;
        let floating = Settings::from_saved(taken).unwrap().floating;
        assert_eq!(floating.paste_last, None);
        assert_eq!(floating.notetaker, option(9));
        assert!(floating.paste_last_given, "it is not tried again");

        // Also from before pasting could have a key at all.
        let right =
            r#"{"floating":{"rewrite":{"kind":"keys","modifiers":["right_option"],"code":9}}}"#;
        assert_eq!(
            Settings::from_saved(right).unwrap().floating.paste_last,
            None
        );
    }

    #[test]
    fn the_card_gets_its_key_unless_it_is_taken() {
        let improve = |saved| Settings::from_saved(saved).unwrap().floating.improve;
        assert_eq!(Settings::default().floating.improve, option(15));
        assert_eq!(improve(r#"{"floating":{"show":true}}"#), option(15));
        let taken = r#"{"floating":{"rewrite":{"kind":"keys","modifiers":["option"],"code":15}}}"#;
        assert_eq!(improve(taken), None);
        // Taken away by the person, it stays away.
        assert_eq!(improve(r#"{"floating":{"improve":null}}"#), None);
    }

    #[test]
    fn reading_and_remembering_are_off_until_somebody_turns_them_on() {
        for settings in [Settings::default(), Settings::from_saved("{}").unwrap()] {
            assert!(!settings.typing_check.on && !settings.writing_memory.on);
            assert!(!settings.online.rewrites);
        }
    }
}
