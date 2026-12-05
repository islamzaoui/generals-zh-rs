//! Discovered external game asset roots and their validation.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::archives::sorted_big_archives;
use crate::error::VfsError;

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

pub(crate) fn validate_required_archives(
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
