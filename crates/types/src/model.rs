use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ModelPurpose {
    SpeechToText,
    SpeakerDiarization,
    VoiceActivity,
    /// Writes summaries and titles from a transcript.
    Summary,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelFile {
    pub name: String,
    pub url: String,
    pub sha256: String,
    #[ts(type = "number")]
    pub bytes: u64,
}

/// A catalogue entry. New models of a known runtime are data, not code.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelDescriptor {
    pub id: String,
    pub name: String,
    pub version: String,
    pub purpose: ModelPurpose,
    /// Adapter key, for example "whisper.cpp" or "sherpa-onnx".
    pub runtime: String,
    /// Language codes; ["multilingual"] or [] when not applicable.
    pub languages: Vec<String>,
    pub platforms: Vec<String>,
    #[ts(type = "number")]
    pub memory_bytes: u64,
    pub gpu: bool,
    pub word_timestamps: bool,
    pub license: String,
    pub files: Vec<ModelFile>,
    /// Ships inside the application and is not listed for download.
    #[serde(default)]
    pub bundled: bool,
    #[serde(default)]
    pub recommended: bool,
    /// Who made the model, for example "OpenAI".
    #[serde(default)]
    pub maker: String,
    /// One plain sentence on when to choose it.
    #[serde(default)]
    pub summary: String,
    /// 0 to 100, measured on Apple Silicon. See docs/model-management.md.
    #[serde(default)]
    pub speed: Option<u8>,
    /// Percent of words right per language in published tests.
    #[serde(default)]
    pub accuracy: BTreeMap<String, u8>,
    /// Quick enough to show words during a recording.
    #[serde(default)]
    pub live: bool,
    /// Leaves out a quieter person or another language when it hears several
    /// sentences at once, so it is given one phrase at a time.
    #[serde(default)]
    pub phrase_by_phrase: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum ModelStatus {
    NotInstalled,
    #[serde(rename_all = "camelCase")]
    Downloading {
        #[ts(type = "number")]
        received_bytes: u64,
        #[ts(type = "number")]
        total_bytes: u64,
    },
    Verifying,
    Installed,
    Failed {
        message: String,
    },
}

/// A model another app has on this Mac.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LocalModel {
    /// Valid until the file moves; not the id of an installed model.
    pub id: String,
    pub name: String,
    /// The app that downloaded it.
    pub app: String,
    pub purpose: ModelPurpose,
    #[ts(type = "number")]
    pub bytes: u64,
}

/// A model of another app that Meeting Desk does not use.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OtherModel {
    pub name: String,
    pub app: String,
    #[ts(type = "number")]
    pub bytes: u64,
    pub reason: NotUsed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum NotUsed {
    /// Its file can be read only by that app.
    Format,
    /// It is for searching by meaning, which this app does not do.
    Search,
    /// It tells voices apart, but has not been tried with this app.
    Voices,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LocalModels {
    pub models: Vec<LocalModel>,
    /// Known ones that cannot be used here, to say why.
    pub others: Vec<OtherModel>,
    /// Apps that also have models in a format only they can run.
    pub unusable_from: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModelInfo {
    pub descriptor: ModelDescriptor,
    pub status: ModelStatus,
    pub active: bool,
    pub loaded: bool,
    /// Imported by the user and not in the trusted catalogue.
    pub unverified: bool,
    /// Space removing it frees now, unfinished downloads included.
    #[ts(type = "number")]
    pub disk_bytes: u64,
}
