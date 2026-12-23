//! Catalogue options of GGUF speech models. They live here because the
//! application checks them and only the worker beside it can run the model.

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

pub fn options(value: &Value, files: &[String]) -> Result<Options> {
    let options: Option<Options> = if value.is_null() {
        Some(Options::default())
    } else {
        serde_json::from_value(value.clone()).ok()
    };
    options
        .filter(|o| o.word_lag_ms <= 500)
        .filter(|_| files.len() == 1 && files[0].ends_with(".gguf"))
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::ModelIncompatible,
                "The model's settings are not valid",
            )
        })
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
    }
}
