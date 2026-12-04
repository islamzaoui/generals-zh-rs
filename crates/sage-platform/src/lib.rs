//! Cross-platform windowing, input, and OS filesystem layer (`Win32Device` replacement).

#![warn(missing_docs)]

/// Platform errors.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    /// Window creation failed.
    #[error("window creation failed: {0}")]
    WindowInit(String),
}
