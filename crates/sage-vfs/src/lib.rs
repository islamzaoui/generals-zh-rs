//! Virtual File System for SAGE: BIG archive reader, asset discovery, and mods mounting.

#![warn(missing_docs)]

pub mod big_archive;
pub mod discovery;

pub use discovery::{AssetDiscoveryOptions, discover_asset_locations};

use std::collections::{BTreeMap, BTreeSet};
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

/// Discovered external game asset roots (never shipped with this binary).
#[derive(Debug, Clone)]
pub struct AssetLocations {
    /// Base Generals installation directory.
    pub generals_dir: PathBuf,
    /// Zero Hour installation directory.
    pub zero_hour_dir: PathBuf,
    /// Local mods directory, normally the application working directory's mods folder.
    pub mods_dir: PathBuf,
    /// Optional retail Documents maps directory, mounted above game archives.
    pub user_maps_dir: Option<PathBuf>,
}

impl AssetLocations {
    /// Verifies the installation directories and mandatory base asset archives.
    ///
    /// Generals requires Textures.big, Terrain.big, W3D.big, and Audio.big.
    /// Zero Hour requires TexturesZH.big, W3DZH.big, and INIZH.big. PatchZH.big
    /// is optional because clean and patched distributions may differ.
    ///
    /// # Errors
    ///
    /// Returns an error when a directory or required archive is missing.
    pub fn validate(&self) -> Result<(), VfsError> {
        if !self.generals_dir.is_dir() {
            return Err(VfsError::MissingGameAssets("Command & Conquer: Generals"));
        }
        if !self.zero_hour_dir.is_dir() {
            return Err(VfsError::MissingGameAssets(
                "Command & Conquer: Generals – Zero Hour",
            ));
        }
        if self.mods_dir.exists() && !self.mods_dir.is_dir() {
            return Err(VfsError::InvalidMount(self.mods_dir.clone()));
        }
        if let Some(user_maps_dir) = &self.user_maps_dir {
            if !user_maps_dir.is_dir() {
                return Err(VfsError::InvalidMount(user_maps_dir.clone()));
            }
        }
        validate_required_archives(
            &self.generals_dir,
            "Generals",
            &["Textures.big", "Terrain.big", "W3D.big", "Audio.big"],
        )?;
        validate_required_archives(
            &self.zero_hour_dir,
            "Zero Hour",
            &["TexturesZH.big", "W3DZH.big", "INIZH.big"],
        )?;
        Ok(())
    }
}

#[derive(Debug)]
enum Mount {
    Big(BigArchive),
}

#[derive(Debug, Clone)]
enum FileSource {
    Loose(PathBuf),
    Big { mount_index: usize, entry: String },
}

/// Normalizes a virtual path to lowercase forward-slash form.
///
/// Empty components and current-directory components are removed. Parent
/// traversal, NUL bytes, and paths that normalize to an empty value are rejected
/// by returning an empty string.
#[must_use]
pub fn normalize_vfs_path(path: &str) -> String {
    if path.contains('\0') {
        return String::new();
    }
    let normalized = path.replace('\\', "/");
    let mut components = Vec::new();
    for component in normalized.split('/') {
        match component {
            "" | "." => {}
            ".." => return String::new(),
            value => components.push(value.to_ascii_lowercase()),
        }
    }
    components.join("/")
}

/// Layered virtual file system. Earlier mounts override later mounts.
#[derive(Debug, Default)]
pub struct VirtualFileSystem {
    mounts: Vec<Mount>,
    mount_paths: Vec<PathBuf>,
    index: BTreeMap<String, FileSource>,
}

impl VirtualFileSystem {
    /// Registers a loose directory or BIGF/BIG4 archive in priority order.
    ///
    /// The first mounted source containing a virtual path wins.
    ///
    /// # Errors
    ///
    /// Returns an error if the path cannot be read or is not a directory or BIG archive.
    pub fn add_mount(&mut self, path: impl AsRef<Path>) -> Result<(), VfsError> {
        let path = path.as_ref();
        if path.is_dir() {
            self.mount_directory(path)
        } else if path.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("big"))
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
    /// Returns an error if the directory cannot be enumerated.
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
                    let relative = path
                        .strip_prefix(&root)
                        .map_err(|_| VfsError::InvalidMount(root.clone()))?;
                    let key = normalize_vfs_path(&relative.to_string_lossy());
                    if !key.is_empty() {
                        discovered.entry(key).or_insert(FileSource::Loose(path));
                    }
                }
            }
        }

        self.mount_paths.push(root);
        for (key, source) in discovered {
            self.index.entry(key).or_insert(source);
        }
        Ok(())
    }

    /// Mounts a memory-mapped BIGF or BIG4 archive.
    ///
    /// # Errors
    ///
    /// Returns an error if the archive cannot be opened or validated.
    pub fn mount_big(&mut self, path: impl AsRef<Path>) -> Result<(), VfsError> {
        let archive = BigArchive::open(path)?;
        let mount_index = self.mounts.len();
        for entry in archive.file_names() {
            let key = normalize_vfs_path(entry);
            if !key.is_empty() {
                self.index
                    .entry(key.clone())
                    .or_insert_with(|| FileSource::Big {
                        mount_index,
                        entry: key,
                    });
            }
        }
        self.mount_paths.push(archive.path().to_path_buf());
        self.mounts.push(Mount::Big(archive));
        Ok(())
    }

    /// Mounts assets with Zero Hour-compatible override precedence.
    ///
    /// Highest to lowest: mod loose files; mod BIG archives (reverse lexical
    /// mounting, matching the legacy overwrite-on-load behavior); user Maps
    /// loose files; Zero Hour BIG archives; Generals base BIG archives.
    ///
    /// # Errors
    ///
    /// Returns an error if a configured directory cannot be enumerated or an archive is invalid.
    pub fn mount_asset_locations(&mut self, locations: &AssetLocations) -> Result<(), VfsError> {
        if locations.mods_dir.is_dir() {
            self.mount_directory(&locations.mods_dir)?;
            let mut mod_archives = sorted_big_archives(&locations.mods_dir)?;
            mod_archives.reverse();
            for archive in mod_archives {
                self.mount_big(archive)?;
            }
        }

        if let Some(user_maps_dir) = locations.user_maps_dir.as_deref() {
            if user_maps_dir.is_dir() {
                self.mount_directory(user_maps_dir)?;
            }
        }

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
        let key = normalize_vfs_path(virtual_path);
        !key.is_empty() && self.index.contains_key(&key)
    }

    /// Reads a virtual file, returning None when no mounted source contains it.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if a loose file cannot be read.
    pub fn read(&self, virtual_path: &str) -> Result<Option<Vec<u8>>, VfsError> {
        let key = normalize_vfs_path(virtual_path);
        if key.is_empty() {
            return Ok(None);
        }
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

    /// Iterates over all indexed virtual paths in stable lexical order.
    ///
    /// Paths are normalized to lowercase forward-slash form. This is useful
    /// for asset discovery without exposing the underlying mount/index storage.
    pub fn virtual_paths(&self) -> impl Iterator<Item = &str> {
        self.index.keys().map(String::as_str)
    }

    /// Returns true when no virtual files are indexed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }
}

fn validate_required_archives(
    directory: &Path,
    game: &'static str,
    required: &[&'static str],
) -> Result<(), VfsError> {
    let archives = sorted_big_archives(directory)?;
    let names = archives
        .iter()
        .filter_map(|path| path.file_name())
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    for archive in required {
        if !names.contains(&archive.to_ascii_lowercase()) {
            return Err(VfsError::MissingRequiredArchive {
                game,
                archive,
                directory: directory.to_path_buf(),
            });
        }
    }
    Ok(())
}

fn sorted_big_archives(directory: &Path) -> Result<Vec<PathBuf>, VfsError> {
    if !directory.is_dir() {
        return Err(VfsError::InvalidMount(directory.to_path_buf()));
    }

    let mut archives = Vec::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(current) = pending.pop() {
        let mut entries = fs::read_dir(&current)?.collect::<Result<Vec<_>, _>>()?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries.into_iter().rev() {
            let file_type = entry.file_type()?;
            if file_type.is_dir() {
                pending.push(entry.path());
            } else if file_type.is_file()
                && entry.path().extension().is_some_and(|extension| {
                    extension.to_string_lossy().eq_ignore_ascii_case("big")
                })
            {
                let path = entry.path();
                let relative = path
                    .strip_prefix(directory)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/")
                    .to_ascii_lowercase();
                // Pinned BIGFileSystem.cpp skips the duplicate Zero Hour INIZH
                // payload under Data/INI to avoid duplicate archive CRC input.
                if relative.ends_with("data/ini/inizh.big") {
                    continue;
                }
                archives.push(path);
            }
        }
    }

    archives.sort_by_key(|path| {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let relative = path
            .strip_prefix(directory)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase();
        (name, relative)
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
    fn traversal_paths_and_absolute_paths_are_not_indexed_as_virtual_files() {
        let root = temp_dir("traversal");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("safe.txt"), b"safe").unwrap();
        let mut vfs = VirtualFileSystem::default();
        vfs.mount_directory(&root).unwrap();
        assert_eq!(vfs.read("../safe.txt").unwrap(), None);
        assert_eq!(vfs.read("safe.txt").unwrap(), Some(b"safe".to_vec()));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn sorted_archive_discovery_is_recursive_and_case_insensitive() {
        let root = temp_dir("archive-recursive");
        fs::create_dir_all(root.join("nested")).unwrap();
        fs::write(root.join("nested").join("W3D.BIG"), b"").unwrap();
        fs::write(root.join("PatchZH.big"), b"").unwrap();
        let sorted = sorted_big_archives(&root).unwrap();
        assert_eq!(sorted.len(), 2);
        assert!(sorted[0].ends_with("PatchZH.big"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn duplicate_zero_hour_ini_archive_is_not_mounted() {
        let root = temp_dir("duplicate-inizh");
        fs::create_dir_all(root.join("Data/INI")).unwrap();
        fs::write(root.join("INIZH.big"), b"root").unwrap();
        fs::write(root.join("Data/INI/INIZH.big"), b"duplicate").unwrap();
        let archives = sorted_big_archives(&root).unwrap();
        assert_eq!(archives.len(), 1);
        assert!(archives[0].ends_with("INIZH.big"));
        assert_eq!(archives[0].parent(), Some(root.as_path()));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn required_archive_validation_is_case_insensitive() {
        let root = temp_dir("validate");
        fs::create_dir_all(&root).unwrap();
        for name in ["textures.big", "terrain.big", "w3d.big", "audio.big"] {
            fs::write(root.join(name), b"").unwrap();
        }
        assert!(
            validate_required_archives(
                &root,
                "Generals",
                &["Textures.big", "Terrain.big", "W3D.big", "Audio.big"],
            )
            .is_ok()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn asset_locations_validate_required_archives_recursively() {
        let root = temp_dir("asset-validation");
        let generals = root.join("generals");
        let zero_hour = root.join("zero-hour");
        fs::create_dir_all(generals.join("Data")).unwrap();
        fs::create_dir_all(zero_hour.join("Data/INI")).unwrap();
        for name in ["Textures.big", "Terrain.big", "W3D.big", "Audio.big"] {
            fs::write(generals.join(name), b"").unwrap();
        }
        for name in ["TexturesZH.big", "W3DZH.big", "INIZH.big"] {
            fs::write(zero_hour.join(name), b"").unwrap();
        }
        // Retail installs may also contain this duplicate; upstream deliberately skips it.
        fs::write(zero_hour.join("Data/INI/INIZH.big"), b"").unwrap();

        let locations = AssetLocations {
            generals_dir: generals.clone(),
            zero_hour_dir: zero_hour.clone(),
            mods_dir: root.join("mods"),
            user_maps_dir: None,
        };
        assert!(locations.validate().is_ok());

        fs::remove_file(generals.join("W3D.big")).unwrap();
        assert!(matches!(
            locations.validate(),
            Err(VfsError::MissingRequiredArchive {
                game: "Generals",
                archive: "W3D.big",
                ..
            })
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn normalization_rejects_parent_traversal() {
        assert_eq!(normalize_vfs_path("../outside.ini"), "");
        assert_eq!(
            normalize_vfs_path("Data/./INI/Test.INI"),
            "data/ini/test.ini"
        );
    }
    fn write_big_archive(path: &Path, virtual_name: &str, payload: &[u8]) {
        let name = virtual_name.as_bytes();
        let first_data_offset = 16 + 8 + name.len() + 1;
        let archive_size = first_data_offset + payload.len();
        let mut bytes = Vec::with_capacity(archive_size);
        bytes.extend_from_slice(b"BIGF");
        bytes.extend_from_slice(&u32::try_from(archive_size).unwrap().to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_be_bytes());
        bytes.extend_from_slice(&u32::try_from(first_data_offset).unwrap().to_be_bytes());
        bytes.extend_from_slice(&u32::try_from(first_data_offset).unwrap().to_be_bytes());
        bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
        bytes.extend_from_slice(name);
        bytes.push(0);
        bytes.extend_from_slice(payload);
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn asset_mount_order_applies_mod_maps_zero_hour_and_generals_precedence() {
        let root = temp_dir("asset-order");
        let mods = root.join("mods");
        let maps = root.join("user-maps");
        let zero_hour = root.join("zero-hour");
        let generals = root.join("generals");
        fs::create_dir_all(mods.join("Data")).unwrap();
        fs::create_dir_all(&maps).unwrap();
        fs::create_dir_all(&zero_hour).unwrap();
        fs::create_dir_all(&generals).unwrap();

        fs::write(mods.join("Data/priority.txt"), b"mod loose").unwrap();
        fs::write(maps.join("user.map"), b"user map").unwrap();
        write_big_archive(&mods.join("a.big"), "Data/mod-archive.txt", b"earlier");
        write_big_archive(&mods.join("z.big"), "Data/mod-archive.txt", b"later");
        write_big_archive(
            &zero_hour.join("PatchZH.big"),
            "Data/game-data.txt",
            b"patch",
        );
        write_big_archive(
            &zero_hour.join("TexturesZH.big"),
            "Data/game-data.txt",
            b"zero hour",
        );
        write_big_archive(
            &generals.join("Textures.big"),
            "Data/game-data.txt",
            b"generals",
        );

        let locations = AssetLocations {
            generals_dir: generals.clone(),
            zero_hour_dir: zero_hour.clone(),
            mods_dir: mods,
            user_maps_dir: Some(maps),
        };
        let mut vfs = VirtualFileSystem::default();
        vfs.mount_asset_locations(&locations).unwrap();

        assert_eq!(
            vfs.read("data/priority.txt").unwrap(),
            Some(b"mod loose".to_vec())
        );
        assert_eq!(
            vfs.read("DATA/MOD-ARCHIVE.TXT").unwrap(),
            Some(b"later".to_vec())
        );
        assert_eq!(vfs.read("user.map").unwrap(), Some(b"user map".to_vec()));
        assert_eq!(
            vfs.read("data/game-data.txt").unwrap(),
            Some(b"patch".to_vec())
        );

        drop(vfs);
        fs::remove_dir_all(root).unwrap();
    }
}
