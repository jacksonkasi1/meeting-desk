use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ErrorCode {
    PermissionDenied,
    DeviceUnavailable,
    InvalidInput,
    InvalidState,
    NotFound,
    StorageUnavailable,
    DiskFull,
    Encryption,
    AudioCorrupted,
    AudioDisposed,
    ModelMissing,
    ModelCorrupted,
    ModelIncompatible,
    InsufficientMemory,
    WorkerCrashed,
    Network,
    Cancelled,
    Internal,
}

/// The one error type that crosses crates and reaches the UI. `message` and
/// `action` are shown to the user, so they must never hold transcript text,
/// key material, or a file path beyond a file name.
#[derive(Debug, Clone, Serialize, serde::Deserialize, TS, thiserror::Error, PartialEq)]
#[error("{message}")]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
    pub action: Option<String>,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            action: None,
        }
    }

    pub fn with_action(mut self, action: impl Into<String>) -> Self {
        self.action = Some(action.into());
        self
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, message)
    }

    pub fn cancelled() -> Self {
        Self::new(ErrorCode::Cancelled, "Cancelled")
    }
}

pub type Result<T, E = AppError> = std::result::Result<T, E>;
