//! Layered virtual file system and mount management.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::archives::sorted_big_archives;
use crate::big_archive::BigArchive;
use crate::error::VfsError;
use crate::locations::AssetLocations;
use crate::path::normalize_vfs_path;

#[derive(Debug)]
enum Mount {
    Big(BigArchive),
}

#[derive(Debug, Clone)]
enum FileSource {
    Loose(PathBuf),
    Big { mount_index: usize, entry: String },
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
        self.prefer_larger_base_textures();
        Ok(())
    }

    /// Applies the upstream texture size rule (`W3DFileSystem::reprioritizeTexturesBySize`,
    /// enabled by `PRIORITIZE_TEXTURES_BY_SIZE`).
    ///
    /// When an `Art/Textures/` image is provided by both `TexturesZH.big` and
    /// `Textures.big`, the `Textures.big` copy wins if it is strictly larger.
    /// Mod and other higher-priority sources are never replaced, because only
    /// a winner that comes from `TexturesZH.big` is considered.
    fn prefer_larger_base_textures(&mut self) {
        let mut replacements = Vec::new();
        for (key, source) in &self.index {
            if !is_image_texture(key) {
                continue;
            }
            let FileSource::Big { mount_index, entry } = source else {
                continue;
            };
            let Some(winner) = self.archive_at(*mount_index) else {
                continue;
            };
            if !is_archive_named(winner, ZERO_HOUR_TEXTURES) {
                continue;
            }
            let Some(winner_len) = winner.read(entry).map(<[u8]>::len) else {
                continue;
            };
            let superior = self
                .mounts
                .iter()
                .enumerate()
                .find_map(|(index, mount)| match mount {
                    Mount::Big(archive)
                        if is_archive_named(archive, GENERALS_TEXTURES)
                            && archive.contains(key) =>
                    {
                        archive.read(key).map(|bytes| (index, bytes.len()))
                    }
                    Mount::Big(_) => None,
                });
            if let Some((index, len)) = superior {
                if len > winner_len {
                    replacements.push((
                        key.clone(),
                        FileSource::Big {
                            mount_index: index,
                            entry: key.clone(),
                        },
                    ));
                }
            }
        }
        for (key, source) in replacements {
            self.index.insert(key, source);
        }
    }

    fn archive_at(&self, mount_index: usize) -> Option<&BigArchive> {
        match self.mounts.get(mount_index)? {
            Mount::Big(archive) => Some(archive),
        }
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

/// Base-game and Zero Hour archive names used by the texture size rule.
const GENERALS_TEXTURES: &str = "Textures.big";
const ZERO_HOUR_TEXTURES: &str = "TexturesZH.big";

/// `Art/Textures/` image paths (normalized), the directory `TGA_DIR_PATH` names.
fn is_image_texture(key: &str) -> bool {
    // Keys are normalized to lowercase, so the extension check is case-stable.
    key.starts_with("art/textures/")
        && Path::new(key)
            .extension()
            .is_some_and(|extension| extension == "tga" || extension == "dds")
}

fn is_archive_named(archive: &BigArchive, name: &str) -> bool {
    archive
        .path()
        .file_name()
        .is_some_and(|file| file.to_string_lossy().eq_ignore_ascii_case(name))
}
