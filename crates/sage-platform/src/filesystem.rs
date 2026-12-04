//! Portable filesystem operations used by platform-facing subsystems.

use std::path::{Path, PathBuf};

use crate::PlatformError;

/// Operating-system filesystem adapter.
///
/// This deliberately exposes paths as native `Path` values while keeping
/// filesystem access out of deterministic game-logic code.
#[derive(Debug, Clone, Copy, Default)]
pub struct PlatformFileSystem;

impl PlatformFileSystem {
    /// Returns the process working directory.
    ///
    /// # Errors
    ///
    /// Returns an error if the operating system cannot determine the current directory.
    pub fn current_dir() -> Result<PathBuf, PlatformError> {
        Ok(std::env::current_dir()?)
    }

    /// Resolves a path to its canonical absolute form.
    ///
    /// # Errors
    ///
    /// Returns an error if the path does not exist or cannot be canonicalized.
    pub fn canonicalize(path: impl AsRef<Path>) -> Result<PathBuf, PlatformError> {
        Ok(std::fs::canonicalize(path)?)
    }

    /// Reads an entire file into memory.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be opened or read.
    pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>, PlatformError> {
        Ok(std::fs::read(path)?)
    }

    /// Writes all bytes to a file, creating or truncating it.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be created or written.
    pub fn write(path: impl AsRef<Path>, contents: &[u8]) -> Result<(), PlatformError> {
        Ok(std::fs::write(path, contents)?)
    }

    /// Creates a directory and all missing parent directories.
    ///
    /// # Errors
    ///
    /// Returns an error if any directory cannot be created.
    pub fn create_dir_all(path: impl AsRef<Path>) -> Result<(), PlatformError> {
        Ok(std::fs::create_dir_all(path)?)
    }

    /// Returns whether a path currently exists.
    #[must_use]
    pub fn exists(path: impl AsRef<Path>) -> bool {
        path.as_ref().exists()
    }

    /// Returns metadata for a path.
    ///
    /// # Errors
    ///
    /// Returns an error if the path does not exist or its metadata is inaccessible.
    pub fn metadata(path: impl AsRef<Path>) -> Result<std::fs::Metadata, PlatformError> {
        Ok(std::fs::metadata(path)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_directory_is_absolute() {
        assert!(PlatformFileSystem::current_dir().unwrap().is_absolute());
    }

    #[test]
    fn existence_check_handles_missing_paths() {
        assert!(!PlatformFileSystem::exists(Path::new(
            "this-path-should-not-exist-generals-zh-rs"
        )));
    }
}
