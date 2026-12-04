//! Virtual File System for SAGE: `.big` archive reader, standalone Generals + Zero Hour
//! asset discovery, and `/mods` folder mounting.

#![warn(missing_docs)]

pub mod big_archive;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Errors produced by the SAGE virtual file system.
#[derive(Debug, thiserror::Error)]
pub enum VfsError {
    /// Underlying I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Invalid `.big` archive header.
    #[error("invalid BIG archive magic in `{0}`")]
    InvalidBigHeader(PathBuf),

    /// BIGF directory entries or file ranges are malformed.
    #[error("invalid BIG archive directory in `{0}`")]
    InvalidBigDirectory(PathBuf),

    /// Required game installation directory was not found.
    #[error("could not locate required game assets for `{0}`")]
    MissingGameAssets(&'static str),
}

/// Discovered external game asset roots (never shipped with this binary).
#[derive(Debug, Clone)]
pub struct AssetLocations {
    /// Base *Command & Conquer: Generals* installation directory.
    pub generals_dir: PathBuf,
    /// *Command & Conquer: Generals – Zero Hour* installation directory.
    pub zero_hour_dir: PathBuf,
    /// Local `./mods` directory replacing root-folder modding.
    pub mods_dir: PathBuf,
}

/// Normalized virtual path key (lowercase, forward-slash separated).
#[must_use]
pub fn normalize_vfs_path(path: &str) -> String {
    path.replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase()
}

/// Layered virtual file system mounting `/mods`, Zero Hour, and Generals base archives.
#[derive(Debug, Default)]
pub struct VirtualFileSystem {
    mounts: Vec<PathBuf>,
    index: BTreeMap<String, PathBuf>,
}

impl VirtualFileSystem {
    /// Registers a mount root or `.big` archive in priority order.
    pub fn add_mount(&mut self, path: impl AsRef<Path>) {
        self.mounts.push(path.as_ref().to_path_buf());
    }

    /// Returns mounted paths in priority order (highest first).
    #[must_use]
    pub fn mounts(&self) -> &[PathBuf] {
        &self.mounts
    }

    /// Checks if a normalized virtual path exists in the mounted index.
    #[must_use]
    pub fn exists(&self, virtual_path: &str) -> bool {
        self.index.contains_key(&normalize_vfs_path(virtual_path))
    }
}
