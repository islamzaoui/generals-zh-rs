//! Ported from: Core/GameEngine/Source/Common/System/LocalFileSystem.cpp, Core/GameEngineDevice/Source/StdDevice/Common/StdLocalFileSystem.cpp, Core/GameEngineDevice/Source/Win32Device/Common/Win32LocalFileSystem.cpp, and Core/GameEngine/Source/Common/System/LocalFile.cpp.
//! Portable filesystem operations used by platform-facing subsystems.

mod list;
mod paths;

use std::{
    fs::OpenOptions,
    io::{BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

static TEMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(0);

use crate::PlatformError;

/// Default buffered-I/O capacity, mirroring upstream `File::BUFFERSIZE`
/// (`BUFSIZ`) from Core/GameEngine/Include/Common/file.h.
pub const DEFAULT_BUFFER_SIZE: usize = 8192;

/// File size and modification time, mirroring upstream `FileInfo` from
/// Core/GameEngine/Include/Common/FileSystem.h.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformFileInfo {
    /// File size in bytes (`sizeHigh`/`sizeLow` combined upstream).
    pub size: u64,
    /// Last-write time when the platform reports one.
    pub modified: Option<SystemTime>,
}

impl PlatformFileInfo {
    /// High 32 bits of the file size, as in upstream `FileInfo::sizeHigh`.
    #[must_use]
    pub const fn size_high(&self) -> u32 {
        (self.size >> 32) as u32
    }

    /// Low 32 bits of the file size, as in upstream `FileInfo::sizeLow`.
    #[must_use]
    pub const fn size_low(&self) -> u32 {
        #[allow(clippy::cast_possible_truncation)]
        let low = self.size as u32;
        low
    }
}

fn not_found(path: &Path) -> PlatformError {
    PlatformError::Io(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        format!("no such file: {}", path.display()),
    ))
}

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

    /// Reads a UTF-8 text file.
    ///
    /// # Errors
    /// Returns an error if the file cannot be read or contains invalid UTF-8.
    pub fn read_to_string(path: impl AsRef<Path>) -> Result<String, PlatformError> {
        Ok(std::fs::read_to_string(path)?)
    }

    /// Writes all bytes to a file, creating or truncating it.
    ///
    /// # Errors
    /// Returns an error if the file cannot be created or written.
    pub fn write(path: impl AsRef<Path>, contents: &[u8]) -> Result<(), PlatformError> {
        Ok(std::fs::write(path, contents)?)
    }

    /// Writes through a sibling temporary file and renames it into place.
    ///
    /// The final rename is atomic on filesystems and platforms that support
    /// replacement renames. The temporary file is created beside the target
    /// to avoid cross-filesystem moves.
    ///
    /// # Errors
    /// Returns an error if the temporary file cannot be written or renamed.
    pub fn write_atomic(path: impl AsRef<Path>, contents: &[u8]) -> Result<(), PlatformError> {
        let path = path.as_ref();
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        std::fs::create_dir_all(parent)?;
        let file_name = path.file_name().unwrap_or_default().to_string_lossy();
        let nonce = TEMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temporary = parent.join(format!(".{file_name}.{}.{}.tmp", std::process::id(), nonce));
        let result = (|| {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            file.write_all(contents)?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&temporary, path)?;
            Ok::<(), std::io::Error>(())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result.map_err(PlatformError::from)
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
    /// The platform's native enumeration order is preserved; callers that need
    /// deterministic virtual-path order should sort after normalization.
    ///
    /// # Errors
    /// Returns an error if the directory cannot be read or an entry cannot be inspected.
    pub fn read_dir(path: impl AsRef<Path>) -> Result<Vec<PathBuf>, PlatformError> {
        std::fs::read_dir(path)?
            .map(|entry| entry.map(|item| item.path()).map_err(PlatformError::from))
            .collect()
    }

    /// Opens a file for streaming reads.
    ///
    /// The path is passed through `fix_filename_from_windows_path` as
    /// upstream `openFile` does; on unix a path that cannot be resolved
    /// (even case-insensitively) fails with a not-found error.
    ///
    /// # Errors
    /// Returns an error if the file cannot be opened.
    pub fn open_read(path: impl AsRef<Path>) -> Result<std::fs::File, PlatformError> {
        let fixed = Self::fix_filename_from_windows_path(path.as_ref(), false);
        if fixed.as_os_str().is_empty() {
            return Err(not_found(path.as_ref()));
        }
        Ok(OpenOptions::new().read(true).open(fixed)?)
    }

    /// Opens a file for buffered streaming reads.
    ///
    /// `capacity` mirrors upstream `openFile`'s `bufferSize` argument
    /// (`File::BUFFERSIZE` by default); a capacity of `0` selects the
    /// smallest buffer instead of upstream's unbuffered `_IONBF` mode.
    ///
    /// # Errors
    /// Returns an error if the file cannot be opened.
    pub fn open_read_buffered(
        path: impl AsRef<Path>,
        capacity: usize,
    ) -> Result<BufReader<std::fs::File>, PlatformError> {
        Ok(BufReader::with_capacity(
            capacity.max(1),
            Self::open_read(path)?,
        ))
    }

    /// Opens a file for streaming writes, optionally truncating existing contents.
    ///
    /// The file is created when it does not already exist, and missing
    /// parent directories are created first, as upstream `openFile` does
    /// for `File::WRITE` access.
    ///
    /// # Errors
    /// Returns an error if the parent directories or the file cannot be created or opened.
    pub fn open_write(
        path: impl AsRef<Path>,
        truncate: bool,
    ) -> Result<std::fs::File, PlatformError> {
        let fixed = Self::fix_filename_from_windows_path(path.as_ref(), true);
        if let Some(parent) = fixed.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        Ok(OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(truncate)
            .open(fixed)?)
    }

    /// Opens a file for buffered streaming writes.
    ///
    /// `capacity` mirrors upstream `openFile`'s `bufferSize` argument
    /// (`File::BUFFERSIZE` by default); see `open_read_buffered`.
    ///
    /// # Errors
    /// Returns an error if the parent directories or the file cannot be created or opened.
    pub fn open_write_buffered(
        path: impl AsRef<Path>,
        truncate: bool,
        capacity: usize,
    ) -> Result<BufWriter<std::fs::File>, PlatformError> {
        Ok(BufWriter::with_capacity(
            capacity.max(1),
            Self::open_write(path, truncate)?,
        ))
    }

    /// Opens a file for appending writes, creating it and any missing
    /// parent directories when needed (`File::APPEND | File::WRITE`).
    ///
    /// # Errors
    /// Returns an error if the parent directories or the file cannot be created or opened.
    pub fn open_append(path: impl AsRef<Path>) -> Result<std::fs::File, PlatformError> {
        let fixed = Self::fix_filename_from_windows_path(path.as_ref(), true);
        if let Some(parent) = fixed.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        Ok(OpenOptions::new()
            .append(true)
            .create(true)
            .open(fixed)?)
    }

    /// Returns size and modification time for a path
    /// (upstream `LocalFileSystem::getFileInfo`).
    ///
    /// # Errors
    /// Returns an error if the path does not exist or cannot be inspected.
    pub fn get_file_info(path: impl AsRef<Path>) -> Result<PlatformFileInfo, PlatformError> {
        let fixed = Self::fix_filename_from_windows_path(path.as_ref(), false);
        if fixed.as_os_str().is_empty() {
            return Err(not_found(path.as_ref()));
        }
        let metadata = std::fs::metadata(fixed)?;
        Ok(PlatformFileInfo {
            size: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }

    /// Removes a file.
    ///
    /// # Errors
    /// Returns an error if the file cannot be removed.
    pub fn remove_file(path: impl AsRef<Path>) -> Result<(), PlatformError> {
        Ok(std::fs::remove_file(path)?)
    }

    /// Removes an empty directory.
    ///
    /// # Errors
    /// Returns an error if the directory cannot be removed.
    pub fn remove_dir(path: impl AsRef<Path>) -> Result<(), PlatformError> {
        Ok(std::fs::remove_dir(path)?)
    }

    /// Removes a directory and all of its contents.
    ///
    /// # Errors
    /// Returns an error if the directory tree cannot be removed.
    pub fn remove_dir_all(path: impl AsRef<Path>) -> Result<(), PlatformError> {
        Ok(std::fs::remove_dir_all(path)?)
    }

    /// Returns metadata for the path itself without following a symbolic link.
    ///
    /// # Errors
    /// Returns an error if the path cannot be inspected.
    pub fn symlink_metadata(path: impl AsRef<Path>) -> Result<std::fs::Metadata, PlatformError> {
        Ok(std::fs::symlink_metadata(path)?)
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

    /// Returns whether the path itself is a symbolic link.
    ///
    /// # Errors
    /// Returns an error if the path cannot be inspected.
    pub fn is_symlink(path: impl AsRef<Path>) -> Result<bool, PlatformError> {
        Ok(std::fs::symlink_metadata(path)?.file_type().is_symlink())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;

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
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("sage-platform-{}", std::process::id()));
        let nested = root.join("nested");
        let source = nested.join("source.bin");
        let copy = nested.join("copy.bin");
        PlatformFileSystem::create_dir_all(&nested).unwrap();
        PlatformFileSystem::write(&source, b"portable filesystem").unwrap();
        assert_eq!(
            PlatformFileSystem::read(&source).unwrap(),
            b"portable filesystem"
        );
        let atomic = nested.join("atomic.txt");
        PlatformFileSystem::write_atomic(&atomic, b"initial contents").unwrap();
        PlatformFileSystem::write_atomic(&atomic, b"complete replacement").unwrap();
        assert_eq!(
            PlatformFileSystem::read_to_string(&atomic).unwrap(),
            "complete replacement"
        );
        let mut streamed = PlatformFileSystem::open_write(&atomic, true).unwrap();
        streamed.write_all(b"streamed").unwrap();
        drop(streamed);
        let mut streamed = PlatformFileSystem::open_read(&atomic).unwrap();
        let mut read_back = Vec::new();
        streamed.read_to_end(&mut read_back).unwrap();
        assert_eq!(read_back, b"streamed");
        assert!(PlatformFileSystem::is_file(&source));
        assert_eq!(PlatformFileSystem::copy(&source, &copy).unwrap(), 19);
        assert_eq!(PlatformFileSystem::read_dir(&nested).unwrap().len(), 3);
        PlatformFileSystem::rename(&copy, nested.join("renamed.bin")).unwrap();
        PlatformFileSystem::remove_file(&source).unwrap();
        PlatformFileSystem::remove_file(nested.join("renamed.bin")).unwrap();
        PlatformFileSystem::remove_file(&atomic).unwrap();
        std::fs::remove_dir(&nested).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn file_info_reports_size_and_modification() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("sage-platform-info-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("info.bin");
        PlatformFileSystem::write(&file, b"123456789").unwrap();

        let info = PlatformFileSystem::get_file_info(&file).unwrap();
        assert_eq!(info.size, 9);
        assert_eq!(info.size_high(), 0);
        assert_eq!(info.size_low(), 9);
        assert!(info.modified.is_some());
        assert!(PlatformFileSystem::get_file_info(root.join("missing.bin")).is_err());

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn open_write_creates_parent_directories_and_append_appends() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("sage-platform-append-{}", std::process::id()));
        let file = root.join("deep").join("deeper").join("log.txt");

        let mut writer = PlatformFileSystem::open_write(&file, true).unwrap();
        writer.write_all(b"first").unwrap();
        drop(writer);
        let mut appender = PlatformFileSystem::open_append(&file).unwrap();
        appender.write_all(b"+second").unwrap();
        drop(appender);
        assert_eq!(
            PlatformFileSystem::read_to_string(&file).unwrap(),
            "first+second"
        );

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn buffered_open_round_trips_with_explicit_capacity() {
        use std::io::Read as _;

        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("sage-platform-buffered-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("buffered.txt");

        let mut writer =
            PlatformFileSystem::open_write_buffered(&file, true, DEFAULT_BUFFER_SIZE).unwrap();
        writer.write_all(b"buffered contents go through the writer").unwrap();
        writer.flush().unwrap();
        drop(writer);

        let mut reader = PlatformFileSystem::open_read_buffered(&file, 16).unwrap();
        assert_eq!(reader.capacity(), 16);
        let mut read_back = String::new();
        reader.read_to_string(&mut read_back).unwrap();
        assert_eq!(read_back, "buffered contents go through the writer");

        std::fs::remove_dir_all(&root).unwrap();
    }
}
