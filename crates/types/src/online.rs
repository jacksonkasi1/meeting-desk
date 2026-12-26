//! AI apps on this Mac whose online models may answer for the Assistant. The
//! other way round from `ai_apps`: here Meeting Desk asks them.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum OnlineApp {
    /// Of OpenAI, with the person's ChatGPT plan.
    Codex,
    /// Of Google.
    Antigravity,
}

impl OnlineApp {
    pub const ALL: [Self; 2] = [Self::Codex, Self::Antigravity];

    pub fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
        }
    }

    /// Whether it can be given a picture without a file on the disk. The
    /// standard input of Antigravity takes text only.
    pub fn takes_pictures(self) -> bool {
        self == Self::Codex
    }
}

/// A model of such an app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OnlineModel {
    pub app: OnlineApp,
    /// As the app calls it.
    pub id: String,
    pub name: String,
}

/// Turns speech into words in place of the speech model on this Mac. The sound
/// is sent to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum VoiceService {
    /// The live voice of Codex, with the person's ChatGPT plan.
    Codex,
    /// With the person's own key.
    Deepgram,
    /// With the person's own key.
    #[serde(rename = "openai")]
    OpenAi,
}

impl VoiceService {
    pub const ALL: [Self; 3] = [Self::Codex, Self::Deepgram, Self::OpenAi];

    pub fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Deepgram => "Deepgram",
            Self::OpenAi => "OpenAI",
        }
    }

    /// Stands where the engine names a speech model.
    pub fn model_id(self) -> &'static str {
        match self {
            Self::Codex => "online:codex",
            Self::Deepgram => "online:deepgram",
            Self::OpenAi => "online:openai",
        }
    }

    pub fn of_model(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.model_id() == id)
    }

    pub fn needs_key(self) -> bool {
        self != Self::Codex
    }

    /// Codex hears sound only as fast as it is spoken. An added file may be
    /// hours long, so it is transcribed on this Mac.
    pub fn takes_files(self) -> bool {
        self != Self::Codex
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VoiceServiceInfo {
    pub service: VoiceService,
    /// Its key is saved, or its app is connected. Never says what the key is.
    pub ready: bool,
}

/// What a person decided. Nothing is sent anywhere before they do.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct OnlineSettings {
    pub connected: Vec<OnlineApp>,
    /// Answers for the Assistant in place of the model on this Mac.
    pub assistant: Option<OnlineModel>,
    /// The same model writes summaries and titles too. Then the words of every
    /// new meeting are sent.
    pub summaries: bool,
    /// It also gets the pictures in the notes of the meetings it is asked
    /// about. Those who connected before this existed were not told of it, so
    /// it is off until they agree.
    pub pictures: bool,
    /// The same model writes new versions of a text selected in another app.
    /// Then that text is sent. Off until a person agrees.
    pub rewrites: bool,
    /// Writes the words of dictations and recordings. None is the speech model
    /// on this Mac.
    pub voice: Option<VoiceService>,
}

impl OnlineSettings {
    /// Only what connected apps give, and nothing left on without one.
    pub fn checked(mut self) -> Self {
        let connected = &self.connected;
        self.assistant.take_if(|m| !connected.contains(&m.app));
        self.summaries &= self.assistant.is_some();
        self.rewrites &= self.assistant.is_some();
        let takes = |m: &OnlineModel| m.app.takes_pictures();
        self.pictures &= self.assistant.as_ref().is_some_and(takes);
        let has_codex = connected.contains(&OnlineApp::Codex);
        self.voice
            .take_if(|v| *v == VoiceService::Codex && !has_codex);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum OnlineState {
    NotInstalled,
    SignedOut,
    Ready,
    /// It is there but did not answer.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OnlineAppInfo {
    pub app: OnlineApp,
    pub state: OnlineState,
    /// The app's own choice first. Empty unless it is ready.
    pub models: Vec<OnlineModel>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_stays_on_without_a_connected_app() {
        let model = OnlineModel {
            app: OnlineApp::Codex,
            id: "m".into(),
            name: "M".into(),
        };
        let all = OnlineSettings {
            connected: vec![OnlineApp::Codex],
            assistant: Some(model),
            summaries: true,
            pictures: true,
            rewrites: true,
            voice: Some(VoiceService::Codex),
        };
        assert_eq!(all.clone().checked(), all);
        let gone = OnlineSettings {
            connected: vec![OnlineApp::Antigravity],
            ..all
        };
        let gone = gone.checked();
        assert!(
            gone.assistant.is_none() && !gone.summaries && !gone.pictures && gone.voice.is_none()
        );
        assert!(!gone.rewrites);
        let key = OnlineSettings {
            voice: Some(VoiceService::Deepgram),
            ..OnlineSettings::default()
        };
        assert_eq!(key.clone().checked(), key, "needs no connected app");
    }

    #[test]
    fn pictures_are_off_until_someone_agrees_and_only_for_an_app_that_takes_them() {
        let old = r#"{"connected": ["codex"], "assistant": {"app": "codex", "id": "m", "name": "M"}, "summaries": true}"#;
        let old: OnlineSettings = serde_json::from_str(old).unwrap();
        assert!(old.summaries && !old.pictures);
        let other = OnlineSettings {
            connected: OnlineApp::ALL.to_vec(),
            assistant: old.assistant.map(|m| OnlineModel {
                app: OnlineApp::Antigravity,
                ..m
            }),
            pictures: true,
            ..OnlineSettings::default()
        };
        assert!(!other.checked().pictures);
    }

    #[test]
    fn a_service_is_known_by_its_model_name() {
        for service in VoiceService::ALL {
            assert_eq!(VoiceService::of_model(service.model_id()), Some(service));
        }
        assert_eq!(VoiceService::of_model("whisper-large-v3"), None);
    }
}
