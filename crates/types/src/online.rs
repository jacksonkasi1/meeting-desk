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
}

impl OnlineSettings {
    /// Only models of connected apps, and nothing left on without one.
    pub fn checked(mut self) -> Self {
        let connected = &self.connected;
        self.assistant.take_if(|m| !connected.contains(&m.app));
        self.summaries &= self.assistant.is_some();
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
        };
        assert_eq!(all.clone().checked(), all);
        let gone = OnlineSettings {
            connected: vec![OnlineApp::Antigravity],
            ..all
        };
        let gone = gone.checked();
        assert!(gone.assistant.is_none() && !gone.summaries);
    }
}
