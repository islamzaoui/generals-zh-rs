//! Errors produced by the SAGE virtual file system.

use std::path::PathBuf;

/// Errors produced by the SAGE virtual file system.
#[derive(Debug, thiserror::Error)]
pub enum VfsError {
    /// Underlying I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Invalid BIG archive header.
    #[error("invalid BIG archive magic or header in {0}")]
    InvalidBigHeader(PathBuf),
    /// BIG archive directory entries or file ranges are malformed.
    #[error("invalid BIG archive directory in {0}")]
    InvalidBigDirectory(PathBuf),
    /// A mount is neither a directory nor a supported BIG archive.
    #[error("unsupported mount path {0}")]
    InvalidMount(PathBuf),
    /// A configuration file could not be parsed.
    #[error("invalid asset configuration {path}: {message}")]
    InvalidConfig {
        /// Configuration file path.
        path: PathBuf,
        /// Parser error message.
        message: String,
    },
    /// A supported command-line option is missing its value.
    #[error("missing value for command-line option {0}")]
    InvalidArgument(String),
    /// A required asset archive is missing.
    #[error("missing required {game} archive {archive} in {directory}")]
    MissingRequiredArchive {
        /// Game installation name.
        game: &'static str,
        /// Required archive file name.
        archive: &'static str,
        /// Installation directory that was checked.
        directory: PathBuf,
    },
    /// Required game installation directory was not found.
    #[error("could not locate required game assets for {0}")]
    MissingGameAssets(&'static str),
}
