//! Catalogue options of GGUF models. They live here because the
//! application checks them and only the workers beside it can run the models.

use md_types::{AppError, ErrorCode, Result};
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Options {
    /// How late the model reports words, as measured. Models built for live
    /// use look ahead and name a word only once they are sure of it.
    pub word_lag_ms: u16,
}

/// Models of llama.cpp, for writing and for search, take no settings:
/// everything needed is in their file.
pub fn check_language_model(value: &Value, files: &[String]) -> Result<()> {
    let none = value.is_null() || value.as_object().is_some_and(|o| o.is_empty());
    if none && is_one_file(files) {
        Ok(())
    } else {
        Err(invalid())
    }
}

pub fn options(value: &Value, files: &[String]) -> Result<Options> {
    let options: Option<Options> = if value.is_null() {
        Some(Options::default())
    } else {
        serde_json::from_value(value.clone()).ok()
    };
    options
        .filter(|o| o.word_lag_ms <= 500)
        .filter(|_| is_one_file(files))
        .ok_or_else(invalid)
}

fn is_one_file(files: &[String]) -> bool {
    files.len() == 1 && files[0].ends_with(".gguf")
}

fn invalid() -> AppError {
    AppError::new(
        ErrorCode::ModelIncompatible,
        "The model's settings are not valid",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_known_and_sensible_settings_are_accepted() {
        let file = ["a.gguf".to_string()];
        assert_eq!(options(&Value::Null, &file).unwrap().word_lag_ms, 0);
        assert!(options(&json!({"wordLagMs": 180}), &file).is_ok());
        assert!(options(&json!({"wordLagMs": 5000}), &file).is_err());
        assert!(options(&json!({"beamSize": 5}), &file).is_err());
        assert!(options(&Value::Null, &["a.bin".to_string()]).is_err());
        assert!(options(&Value::Null, &[]).is_err());
        assert!(check_language_model(&Value::Null, &file).is_ok());
        assert!(check_language_model(&json!({"wordLagMs": 1}), &file).is_err());
        assert!(check_language_model(&json!({}), &["a.bin".to_string()]).is_err());
    }
}
