//! The models of FluidVoice this application can run, and their settings.

use md_types::{AppError, ErrorCode, ModelPurpose, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[serde(rename = "cohere-2")]
    Cohere2,
    #[serde(rename = "parakeet-2")]
    Parakeet2,
    #[serde(rename = "parakeet-3")]
    Parakeet3,
    #[serde(rename = "parakeet-pro")]
    ParakeetPro,
    #[serde(rename = "parakeet-mini")]
    ParakeetMini,
    #[serde(rename = "parakeet-pico")]
    ParakeetPico,
    #[serde(rename = "nemotron-3-diarization")]
    Nemotron3Speakers,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub kind: Kind,
}

pub fn options(value: &Value) -> Result<Options> {
    serde_json::from_value(value.clone()).map_err(|_| {
        AppError::new(
            ErrorCode::ModelIncompatible,
            "The model's settings are not valid",
        )
    })
}

/// For the runtime table: the settings must suit the purpose.
pub fn check(value: &Value, purpose: ModelPurpose) -> Result<()> {
    if options(value)?.kind.purpose() == purpose {
        Ok(())
    } else {
        Err(AppError::new(
            ErrorCode::ModelIncompatible,
            "This model does something else",
        ))
    }
}

impl Kind {
    /// As native/fluid spells it.
    pub fn key(self) -> &'static str {
        match self {
            Kind::Cohere2 => "cohere-2",
            Kind::Parakeet2 => "parakeet-2",
            Kind::Parakeet3 => "parakeet-3",
            Kind::ParakeetPro => "parakeet-pro",
            Kind::ParakeetMini => "parakeet-mini",
            Kind::ParakeetPico => "parakeet-pico",
            Kind::Nemotron3Speakers => "nemotron-3-diarization",
        }
    }

    pub fn purpose(self) -> ModelPurpose {
        match self {
            Kind::Nemotron3Speakers => ModelPurpose::SpeakerDiarization,
            _ => ModelPurpose::SpeechToText,
        }
    }

    pub fn languages(self) -> &'static [&'static str] {
        match self {
            Kind::Cohere2 => &[
                "en", "ar", "de", "el", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt", "vi", "zh",
            ],
            Kind::Parakeet3 => &[
                "en", "bg", "cs", "da", "de", "el", "es", "et", "fi", "fr", "hr", "hu", "it", "lt",
                "lv", "mt", "nl", "pl", "pt", "ro", "ru", "sk", "sl", "sv", "uk",
            ],
            Kind::Nemotron3Speakers => &[],
            _ => &["en"],
        }
    }
}
