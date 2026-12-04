//! Video playback abstraction replacing Bink Video.

#![warn(missing_docs)]

/// Video subsystem errors.
#[derive(Debug, thiserror::Error)]
pub enum VideoError {
    /// Video stream could not be decoded.
    #[error("video decode error: {0}")]
    Decode(String),
}
