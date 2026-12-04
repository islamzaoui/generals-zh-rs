//! Cross-platform audio engine replacing Miles Sound System.

#![warn(missing_docs)]

/// Audio subsystem errors.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    /// Failed to initialize audio backend.
    #[error("audio backend initialization failed: {0}")]
    BackendInit(String),
}
