//! The floating control and dictation into any app. See docs/floating.md.

use crate::{AppError, CallNotice, RecordingPhase, VoiceService};
use serde::{Deserialize, Serialize};
use std::fmt;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ModifierKey {
    Option,
    RightOption,
    Control,
    Command,
    Shift,
    Function,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum Shortcut {
    /// Tapped or held alone. Needs Accessibility.
    Modifier { key: ModifierKey },
    /// `code` is the macOS virtual key code: the place of a key, not its
    /// letter.
    Keys {
        modifiers: Vec<ModifierKey>,
        code: u16,
    },
    /// As macOS counts them: 2 is the middle one, 3 and more are at the side.
    Mouse { button: u8 },
}

impl Shortcut {
    /// Whether macOS would take both for the same press. It does not tell the
    /// two Option keys of a combination apart.
    pub fn collides(&self, other: &Shortcut) -> bool {
        let held = |modifiers: &[ModifierKey]| {
            let mut held: Vec<u8> = modifiers
                .iter()
                .map(|key| match key {
                    ModifierKey::RightOption => ModifierKey::Option as u8,
                    key => *key as u8,
                })
                .collect();
            held.sort_unstable();
            held.dedup();
            held
        };
        match (self, other) {
            (
                Shortcut::Keys { modifiers, code },
                Shortcut::Keys {
                    modifiers: others,
                    code: other,
                },
            ) => code == other && held(modifiers) == held(others),
            _ => self == other,
        }
    }
}

/// Where the control rests on a screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FloatPlace {
    #[default]
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct FloatingSettings {
    pub show: bool,
    /// Words appear while a person is still speaking.
    pub live_words: bool,
    /// When it begins and ends to listen.
    pub sounds: bool,
    /// Silences what the Mac plays while it listens.
    pub hush: bool,
    pub place: FloatPlace,
    pub dictate: Option<Shortcut>,
    pub notetaker: Option<Shortcut>,
    pub quick_notes: Option<Shortcut>,
    /// Types the last dictation again.
    pub paste_last: Option<Shortcut>,
    /// Set by the app: `paste_last` got its key once, so that taking the key
    /// away lasts. Settings saved before there was one do not have it.
    pub paste_last_given: bool,
    /// Changes the selected text by what is said. Only a chosen shortcut makes
    /// it read one.
    pub rewrite: Option<Shortcut>,
    /// Opens the card with a new version of the selected text.
    pub improve: Option<Shortcut>,
    /// Set by the app: Accessibility was allowed once, so an update took it
    /// away.
    pub accessibility_was_allowed: bool,
    /// The Notetaker window stays above other apps. Chosen in that window.
    pub notetaker_on_top: bool,
}

/// V, as in the Paste of every app.
const PASTE_LAST_KEY: u16 = 9;
/// R, as in "rewrite".
const IMPROVE_KEY: u16 = 15;

fn option(code: u16) -> Option<Shortcut> {
    Some(Shortcut::Keys {
        modifiers: vec![ModifierKey::Option],
        code,
    })
}

impl FloatingSettings {
    /// For settings saved before pasting had a key of its own: it gets ⌥V,
    /// unless they use that for something else. `own` is the key they chose
    /// themselves. Only once, as `paste_last_given` says from then on.
    pub fn give_paste_last(&mut self, own: Option<Shortcut>) {
        let key = option(PASTE_LAST_KEY);
        let others = [
            &self.dictate,
            &self.notetaker,
            &self.quick_notes,
            &self.rewrite,
        ];
        let taken = others
            .into_iter()
            .flatten()
            .any(|other| key.as_ref().is_some_and(|key| key.collides(other)));
        self.paste_last = own.or(if taken { None } else { key });
        self.paste_last_given = true;
    }

    /// For settings saved before the card existed: it gets ⌥R, unless they use
    /// that for something else. Saved again, the choice is theirs.
    pub fn give_improve(&mut self) {
        let key = option(IMPROVE_KEY);
        let others = [
            &self.dictate,
            &self.notetaker,
            &self.quick_notes,
            &self.paste_last,
            &self.rewrite,
        ];
        let taken = others
            .into_iter()
            .flatten()
            .any(|other| key.as_ref().is_some_and(|key| key.collides(other)));
        self.improve = if taken { None } else { key };
    }
}

impl Default for FloatingSettings {
    fn default() -> Self {
        Self {
            show: true,
            live_words: true,
            sounds: true,
            hush: true,
            place: FloatPlace::Bottom,
            dictate: Some(Shortcut::Modifier {
                key: ModifierKey::Option,
            }),
            notetaker: option(46),   // M
            quick_notes: option(12), // Q
            paste_last: option(PASTE_LAST_KEY),
            paste_last_given: true,
            rewrite: None,
            improve: option(IMPROVE_KEY),
            accessibility_was_allowed: false,
            notetaker_on_top: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FloatAction {
    Dictate,
    Notetaker,
    QuickNotes,
    PasteLast,
    Rewrite,
    /// The card with a new version of the selected text.
    Improve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ShortcutProblem {
    NeedsAccessibility,
    Taken,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShortcutInfo {
    pub action: FloatAction,
    /// As on this keyboard, such as "⌥M". Null when none works now.
    pub label: Option<String>,
    /// Why the chosen one does not work now.
    pub problem: Option<ShortcutProblem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FloatForm {
    Rest,
    /// The three buttons.
    Open,
    /// A slim offer to record a call.
    Call,
    /// Dictating.
    Live,
    /// The text is on its way, which takes a moment.
    Busy,
    /// A question about a corrected word.
    Learn,
    Card,
    /// A small round mark under the pointer.
    Dragged,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FloatStatus {
    pub form: FloatForm,
    pub place: FloatPlace,
    pub dictation: DictationStatus,
    /// What is said now changes the selected text.
    pub rewrites: bool,
    /// Who turns dictated sound into words, if not this Mac.
    pub voice: Option<VoiceService>,
    pub learn: Option<LearnOffer>,
    /// Seconds change only while the control is open.
    pub recording: Option<FloatRecording>,
    /// Shown while nothing is dictated. A quiet offer waits on the buttons.
    pub call: Option<CallNotice>,
    pub shortcuts: Vec<ShortcutInfo>,
}

/// "Always write “Karthik”?"
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LearnOffer {
    /// What was heard, if that is replaced from now on.
    pub heard: String,
    pub word: String,
    /// It is only saved if they say so.
    pub asks: bool,
    /// It is in the dictionary now, and can be taken out again.
    pub added: bool,
    /// How many more corrected words are asked about after this one.
    pub more: u8,
}

impl fmt::Debug for LearnOffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LearnOffer({} bytes, {})", self.word.len(), self.added)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LearnAnswer {
    Add,
    Undo,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FloatRecording {
    pub phase: RecordingPhase,
    pub elapsed_s: u32,
}

/// Why the text was copied instead of typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum NotTyped {
    NoPermission,
    UpdateTookPermission,
    MovedAway,
    PasswordField,
    NoTextField,
    Interrupted,
    Locked,
    /// Ended with Esc. Not copied either: it is only shown and kept.
    Escaped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum DictationHelp {
    AllowMicrophone,
    ChooseModel,
    AllowTyping,
}

#[derive(Clone, PartialEq, Serialize, TS)]
#[serde(
    tag = "phase",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum DictationStatus {
    Idle,
    /// The microphone is not heard yet.
    Starting {
        id: u32,
    },
    Listening {
        id: u32,
        /// Until the key is let go.
        held: bool,
        waiting_for_model: bool,
    },
    Finishing {
        id: u32,
    },
    /// Only in our own windows. Elsewhere the text itself is the sign.
    Done {
        id: u32,
    },
    Card {
        id: u32,
        text: String,
        copied: bool,
        why: Option<NotTyped>,
    },
    Failed {
        id: u32,
        error: AppError,
        help: Option<DictationHelp>,
        /// Dictating again may go better.
        again: bool,
    },
}

/// Never shows what was dictated.
impl fmt::Debug for DictationStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Idle => f.write_str("Idle"),
            Self::Starting { id } => write!(f, "Starting({id})"),
            Self::Listening { id, .. } => write!(f, "Listening({id})"),
            Self::Finishing { id } => write!(f, "Finishing({id})"),
            Self::Done { id, .. } => write!(f, "Done({id})"),
            Self::Card { id, text, why, .. } => {
                write!(f, "Card({id}, {} bytes, {why:?})", text.len())
            }
            Self::Failed { id, error, .. } => write!(f, "Failed({id}, {:?})", error.code),
        }
    }
}

/// The end of the text only: at most 400 characters together.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DictationWords {
    pub id: u32,
    pub settled: String,
    /// May still change.
    pub partial: String,
}

impl fmt::Debug for DictationWords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bytes = self.settled.len() + self.partial.len();
        write!(f, "DictationWords({}, {bytes} bytes)", self.id)
    }
}

/// In CSS pixels of the control's own page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FloatPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AccessibilityState {
    pub allowed: bool,
    pub was_allowed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_text_hides_what_was_dictated() {
        let card = DictationStatus::Card {
            id: 1,
            text: "marker".into(),
            copied: true,
            why: None,
        };
        let words = DictationWords {
            id: 1,
            settled: "marker".into(),
            partial: "marker".into(),
        };
        let offer = LearnOffer {
            heard: "marker".into(),
            asks: false,
            word: "marker".into(),
            added: false,
            more: 0,
        };
        assert!(!format!("{card:?} {words:?} {offer:?}").contains("marker"));
    }

    #[test]
    fn the_two_option_keys_are_one_to_macos() {
        let keys = |modifiers: &[ModifierKey], code| Shortcut::Keys {
            modifiers: modifiers.to_vec(),
            code,
        };
        let v = keys(&[ModifierKey::Option], 9);
        assert!(v.collides(&keys(&[ModifierKey::RightOption], 9)));
        assert!(!v.collides(&keys(&[ModifierKey::Option], 46)));
        assert!(!v.collides(&keys(&[ModifierKey::Option, ModifierKey::Shift], 9)));
        let lone = Shortcut::Modifier {
            key: ModifierKey::Option,
        };
        assert!(!v.collides(&lone) && lone.collides(&lone.clone()));
    }

    #[test]
    fn settings_from_before_get_the_defaults() {
        let old: crate::Settings = serde_json::from_str(r#"{"autoTitle":false}"#).unwrap();
        assert_eq!(old.floating, FloatingSettings::default());
        assert!(!old.auto_title);
    }
}
