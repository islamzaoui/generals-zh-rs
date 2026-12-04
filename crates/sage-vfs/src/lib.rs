//! Virtual File System for SAGE: BIG archive reader, asset discovery, and mods mounting.

#![warn(missing_docs)]

pub mod big_archive;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::big_archive::BigArchive;

/// Errors produced by the SAGE virtual file system.
#[derive(Debug, thiserror::Error)]
pub enum VfsError {
    /// Underlying I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Invalid BIG archive header.
    #[error("invalid BIG archive magic in {0}")]
    InvalidBigHeader(PathBuf),
    /// BIGF directory entries or file ranges are malformed.
    #[error("invalid BIG archive directory in {0}")]
    InvalidBigDirectory(PathBuf),
    /// A mount is neither a directory nor a supported BIGF archive.
    #[error("unsupported mount path {0}")]
    InvalidMount(PathBuf),
    /// Required game installation directory was not found.
    #[error("could not locate required game assets for {0}")]
    MissingGameAssets(&'static str),
}

/// Discovered external game asset roots (never shipped with this binary).
#[derive(Debug, Clone)]
pub struct AssetLocations {
    /// Base Generals installation directory.
    pub generals_dir: PathBuf,
    /// Zero Hour installation directory.
    pub zero_hour_dir: PathBuf,
    /// Local mods directory.
    pub mods_dir: PathBuf,
}

#[derive(Debug)]
enum Mount {
    Loose,
    Big(BigArchive),
}

#[derive(Debug, Clone)]
enum FileSource {
    Loose(PathBuf),
    Big { mount_index: usize, entry: String },
}

/// Normalized virtual path key (lowercase, forward-slash separated).
#[must_use]
pub fn normalize_vfs_path(path: &str) -> String {
    path.replace('\\', "/")
        .trim_start_matches('/')
        .to_ascii_lowercase()
}

/// Layered virtual file system. Earlier mounts override later mounts.
#[derive(Debug, Default)]
pub struct VirtualFileSystem {
    mounts: Vec<Mount>,
    mount_paths: Vec<PathBuf>,
    index: BTreeMap<String, FileSource>,
}

impl VirtualFileSystem {
    /// Registers a loose directory or BIGF archive in priority order.
    ///
    /// The first mounted source containing a virtual path wins.
    ///
    /// # Errors
    ///
    /// Returns an error if the path cannot be read or is not a directory or BIGF archive.
    pub fn add_mount(&mut self, path: impl AsRef<Path>) -> Result<(), VfsError> {
        let path = path.as_ref();
        if path.is_dir() {
            self.mount_directory(path)
        } else if path.is_file()
            && path.extension().is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("big"))
        {
            self.mount_big(path)
        } else {
            Err(VfsError::InvalidMount(path.to_path_buf()))
        }
    }

    /// Mounts a loose directory recursively.
    ///
    /// Existing virtual paths are not replaced, preserving higher-priority mounts.
    ///
    /// # Errors
    ///
    /// Returns an error if a directory cannot be enumerated.
    pub fn mount_directory(&mut self, root: impl AsRef<Path>) -> Result<(), VfsError> {
        let root = root.as_ref().to_path_buf();
        if !root.is_dir() {
            return Err(VfsError::InvalidMount(root));
        }

        let mut discovered = BTreeMap::new();
        let mut pending = vec![root.clone()];
        while let Some(directory) = pending.pop() {
            let mut entries = fs::read_dir(&directory)?.collect::<Result<Vec<_>, _>>()?;
            entries.sort_by_key(std::fs::DirEntry::file_name);
            for entry in entries.into_iter().rev() {
                let file_type = entry.file_type()?;
                let path = entry.path();
                if file_type.is_dir() {
                    pending.push(path);
                } else if file_type.is_file() {
                    let relative = path.strip_prefix(&root)
                        .map_err(|_| VfsError::InvalidMount(root.clone()))?;
                    let key = normalize_vfs_path(&relative.to_string_lossy());
                    discovered.entry(key).or_insert(FileSource::Loose(path));
                }
            }
        }

        self.mounts.push(Mount::Loose);
        self.mount_paths.push(root);
        for (key, source) in discovered {
            self.index.entry(key).or_insert(source);
        }
        Ok(())
    }

    /// Mounts a memory-mapped BIGF archive.
    ///
    /// # Errors
    ///
    /// Returns an error if the archive cannot be opened or validated.
    pub fn mount_big(&mut self, path: impl AsRef<Path>) -> Result<(), VfsError> {
        let archive = BigArchive::open(path)?;
        let mount_index = self.mounts.len();
        for entry in archive.file_names() {
            let key = normalize_vfs_path(entry);
            self.index.entry(key.clone()).or_insert_with(|| FileSource::Big {
                mount_index,
                entry: key,
            });
        }
        self.mount_paths.push(archive.path().to_path_buf());
        self.mounts.push(Mount::Big(archive));
        Ok(())
    }

    /// Mounts mods, Zero Hour, and Generals assets in documented override order.
    ///
    /// Mod loose files override mod archives; Zero Hour overrides Generals.
    ///
    /// # Errors
    ///
    /// Returns an error if a directory cannot be enumerated or a BIGF archive is invalid.
    pub fn mount_asset_locations(&mut self, locations: &AssetLocations) -> Result<(), VfsError> {
        if locations.mods_dir.is_dir() {
            self.mount_directory(&locations.mods_dir)?;
            for archive in sorted_big_archives(&locations.mods_dir)? {
                self.mount_big(archive)?;
            }
        }

        self.mount_directory(&locations.zero_hour_dir)?;
        for archive in sorted_big_archives(&locations.zero_hour_dir)? {
            self.mount_big(archive)?;
        }

        for archive in sorted_big_archives(&locations.generals_dir)? {
            self.mount_big(archive)?;
        }
        Ok(())
    }

    /// Returns mounted paths in highest-to-lowest priority order.
    #[must_use]
    pub fn mounts(&self) -> &[PathBuf] {
        &self.mount_paths
    }

    /// Checks whether a virtual path exists (case-insensitive).
    #[must_use]
    pub fn exists(&self, virtual_path: &str) -> bool {
        self.index.contains_key(&normalize_vfs_path(virtual_path))
    }

    /// Reads a virtual file, returning None when no mounted source contains it.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if a loose file cannot be read.
    pub fn read(&self, virtual_path: &str) -> Result<Option<Vec<u8>>, VfsError> {
        let key = normalize_vfs_path(virtual_path);
        let Some(source) = self.index.get(&key) else {
            return Ok(None);
        };
        let bytes = match source {
            FileSource::Loose(path) => fs::read(path)?,
            FileSource::Big { mount_index, entry } => {
                let Some(Mount::Big(archive)) = self.mounts.get(*mount_index) else {
                    return Ok(None);
                };
                let Some(bytes) = archive.read(entry) else {
                    return Ok(None);
                };
                bytes.to_vec()
            }
        };
        Ok(Some(bytes))
    }

    /// Returns the number of indexed virtual files.
    #[must_use]
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// Returns true when no virtual files are indexed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
}

fn sorted_big_archives(directory: &Path) -> Result<Vec<PathBuf>, VfsError> {
    if !directory.is_dir() {
        return Err(VfsError::InvalidMount(directory.to_path_buf()));
    }
    let mut archives = fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|path| {
            path.is_file()
                && path.extension()
                    .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("big"))
        })
        .collect::<Vec<_>>();
    archives.sort_by_key(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        (name != "patchzh.big", name)
    });
    Ok(archives)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!("sage-vfs-{label}-{}", std::process::id()))
    }

    #[test]
    fn loose_mounts_are_case_insensitive_and_first_mount_wins() {
        let high = temp_dir("high");
        let low = temp_dir("low");
        fs::create_dir_all(high.join("Data")).unwrap();
        fs::create_dir_all(low.join("data")).unwrap();
        fs::write(high.join("Data/Test.ini"), b"high").unwrap();
        fs::write(low.join("data/test.ini"), b"low").unwrap();

        let mut vfs = VirtualFileSystem::default();
        vfs.mount_directory(&high).unwrap();
        vfs.mount_directory(&low).unwrap();
        assert_eq!(vfs.read("DATA\\TEST.INI").unwrap(), Some(b"high".to_vec()));
        assert!(vfs.exists("data/test.ini"));
        assert_eq!(vfs.len(), 1);

        fs::remove_dir_all(high).unwrap();
        fs::remove_dir_all(low).unwrap();
    }

    #[test]
    fn traversal_paths_do_not_resolve_to_loose_files() {
        let root = temp_dir("traversal");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("safe.txt"), b"safe").unwrap();
        let mut vfs = VirtualFileSystem::default();
        vfs.mount_directory(&root).unwrap();
        assert_eq!(vfs.read("../safe.txt").unwrap(), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn archive_sort_puts_zero_hour_patch_first() {
        let root = temp_dir("sort");
        fs::create_dir_all(&root).unwrap();
        for name in ["W3DZH.big", "PatchZH.big", "INIZH.big"] {
            fs::write(root.join(name), b"").unwrap();
        }
        let sorted = sorted_big_archives(&root).unwrap();
        assert_eq!(sorted[0].file_name().unwrap(), "PatchZH.big");
        fs::remove_dir_all(root).unwrap();
    }
}
