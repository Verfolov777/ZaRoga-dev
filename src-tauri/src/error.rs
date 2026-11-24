//! Unified error type surfaced to the frontend through Tauri commands.

use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Dota 2 is currently running. Close the game before installing or removing a background.")]
    DotaRunning,

    #[error("Dota 2 installation could not be found.")]
    DotaNotFound,

    #[error("No writable language folder is available for injection.")]
    NoLanguageFolder,

    #[error("FFmpeg was not found. Install it from the Settings screen.")]
    FfmpegNotFound,

    #[error("FFprobe was not found. Install it from the Settings screen.")]
    FfprobeNotFound,

    #[error("FFmpeg failed: {0}")]
    FfmpegFailed(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Invalid data: {0}")]
    Invalid(String),

    #[error("{0}")]
    Message(String),
}

impl From<&str> for AppError {
    fn from(s: &str) -> Self {
        AppError::Message(s.to_string())
    }
}

impl From<String> for AppError {
    fn from(s: String) -> Self {
        AppError::Message(s)
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
