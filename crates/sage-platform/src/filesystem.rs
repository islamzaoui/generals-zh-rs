//! Portable filesystem operations used by platform-facing subsystems.

use std::path::{Path, PathBuf};

use crate::PlatformError;

/// Operating-system filesystem adapter.
///
/// Native path semantics are preserved while all fallible operations are
/// exposed through one platform-facing API. Rust's standard library selects
/// the Win32 or POSIX implementation for the target at compile time.
#[derive(Debug, Clone, Copy, Default)]
pub struct PlatformFileSystem;

impl PlatformFileSystem {
    /// Returns the process working directory.
    ///
    /// # Errors
    /// Returns an error if the operating system cannot determine the current directory.
    pub fn current_dir() -> Result<PathBuf, PlatformError> {
        Ok(std::env::current_dir()?)
    }

    /// Resolves a path to its canonical absolute form.
    ///
    /// # Errors
    /// Returns an error if the path does not exist or cannot be canonicalized.
    pub fn canonicalize(path: impl AsRef<Path>) -> Result<PathBuf, PlatformError> {
        Ok(std::fs::canonicalize(path)?)
    }

    /// Reads an entire file into memory.
    ///
    /// # Errors
    /// Returns an error if the file cannot be opened or read.
    pub fn read(path: impl AsRef<Path>) -> Result<Vec<u8>, PlatformError> {
        Ok(std::fs::read(path)?)
    }

    /// Writes all bytes to a file, creating or truncating it.
    ///
    /// # Errors
    /// Returns an error if the file cannot be created or written.
    pub fn write(path: impl AsRef<Path>, contents: &[u8]) -> Result<(), PlatformError> {
        Ok(std::fs::write(path, contents)?)
    }

    /// Creates a directory and all missing parent directories.
    ///
    /// # Errors
    /// Returns an error if any directory cannot be created.
    pub fn create_dir_all(path: impl AsRef<Path>) -> Result<(), PlatformError> {
        Ok(std::fs::create_dir_all(path)?)
    }

    /// Creates a single directory.
    ///
    /// # Errors
    /// Returns an error if the directory cannot be created.
    pub fn create_dir(path: impl AsRef<Path>) -> Result<(), PlatformError> {
        Ok(std::fs::create_dir(path)?)
    }

    /// Returns the entries immediately inside a directory.
    ///
    /// Entries are returned as native paths and are not recursively traversed.
    ///
    /// # Errors
    /// Returns an error if the directory cannot be read or an entry cannot be inspected.
    pub fn read_dir(path: impl AsRef<Path>) -> Result<Vec<PathBuf>, PlatformError> {
        std::fs::read_dir(path)?
            .map(|entry| entry.map(|item| item.path()).map_err(PlatformError::from))
            .collect()
    }

    /// Removes a file.
    ///
    /// # Errors
    /// Returns an error if the file cannot be removed.
    pub fn remove_file(path: impl AsRef<Path>) -> Result<(), PlatformError> {
        Ok(std::fs::remove_file(path)?)
    }

    /// Renames or moves a file or directory.
    ///
    /// # Errors
    /// Returns an error if the source cannot be moved to the destination.
    pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<(), PlatformError> {
        Ok(std::fs::rename(from, to)?)
    }

    /// Copies a file and returns the number of bytes copied.
    ///
    /// # Errors
    /// Returns an error if the source cannot be read or the destination cannot be written.
    pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<u64, PlatformError> {
        Ok(std::fs::copy(from, to)?)
    }

    /// Returns whether a path currently exists.
    #[must_use]
    pub fn exists(path: impl AsRef<Path>) -> bool {
        path.as_ref().exists()
    }

    /// Returns whether a path is a regular file.
    #[must_use]
    pub fn is_file(path: impl AsRef<Path>) -> bool {
        path.as_ref().is_file()
    }

    /// Returns whether a path is a directory.
    #[must_use]
    pub fn is_dir(path: impl AsRef<Path>) -> bool {
        path.as_ref().is_dir()
    }

    /// Returns metadata for a path.
    ///
    /// # Errors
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
    fn existence_checks_handle_missing_paths() {
        let missing = Path::new("this-path-should-not-exist-generals-zh-rs");
        assert!(!PlatformFileSystem::exists(missing));
        assert!(!PlatformFileSystem::is_file(missing));
        assert!(!PlatformFileSystem::is_dir(missing));
    }

    #[test]
    fn file_operations_round_trip() {
        let root = std::env::temp_dir().join(format!("sage-platform-{}", std::process::id()));
        let nested = root.join("nested");
        let source = nested.join("source.bin");
        let copy = nested.join("copy.bin");
        PlatformFileSystem::create_dir_all(&nested).unwrap();
        PlatformFileSystem::write(&source, b"portable filesystem").unwrap();
        assert_eq!(
            PlatformFileSystem::read(&source).unwrap(),
            b"portable filesystem"
        );
        assert!(PlatformFileSystem::is_file(&source));
        assert_eq!(PlatformFileSystem::copy(&source, &copy).unwrap(), 19);
        assert_eq!(PlatformFileSystem::read_dir(&nested).unwrap().len(), 2);
        PlatformFileSystem::rename(&copy, nested.join("renamed.bin")).unwrap();
        PlatformFileSystem::remove_file(&source).unwrap();
        PlatformFileSystem::remove_file(nested.join("renamed.bin")).unwrap();
        std::fs::remove_dir(&nested).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
