use serde::{Deserialize, Serialize};
use thiserror::Error;

pub type CoreResult<T> = Result<T, AppError>;

/// Structured application error suitable for crossing Tauri IPC boundaries
/// without leaking internal OS panics or unvalidated raw stack traces.
#[derive(Debug, Error, Clone, Serialize, Deserialize)]
#[serde(tag = "code", content = "details", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppError {
    #[error("validation error: {message}")]
    Validation { message: String },

    #[error("filesystem error: {message}")]
    Filesystem { message: String },

    #[error("runtime error: {message}")]
    Runtime { message: String },

    #[error("diagnostics error: {message}")]
    Diagnostics { message: String },

    #[error("internal error: {message}")]
    Internal { message: String },
}

impl AppError {
    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation {
            message: message.into(),
        }
    }

    pub fn filesystem(message: impl Into<String>) -> Self {
        Self::Filesystem {
            message: message.into(),
        }
    }

    pub fn runtime(message: impl Into<String>) -> Self {
        Self::Runtime {
            message: message.into(),
        }
    }
}
