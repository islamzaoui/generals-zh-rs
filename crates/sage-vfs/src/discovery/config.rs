//! User configuration file (`generals-zh.toml`) parsing.

use std::fs;
use std::path::{Path, PathBuf};

use directories::{ProjectDirs, UserDirs};
use toml_edit::{DocumentMut, Item};

use crate::VfsError;

#[derive(Debug, Default)]
pub(super) struct ConfigPaths {
    pub(super) generals: Option<PathBuf>,
    pub(super) zero_hour: Option<PathBuf>,
    pub(super) mods: Option<PathBuf>,
    pub(super) user_maps: Option<PathBuf>,
}

pub(super) fn read_config(path: &Path) -> Result<ConfigPaths, VfsError> {
    let source = fs::read_to_string(path)?;
    let document = source
        .parse::<DocumentMut>()
        .map_err(|error| VfsError::InvalidConfig {
            path: path.to_path_buf(),
            message: error.to_string(),
        })?;
    let paths = document.get("paths").and_then(Item::as_table);
    let get_path = |key: &str| {
        paths
            .and_then(|table| table.get(key))
            .or_else(|| document.get(key))
            .and_then(Item::as_str)
            .map(PathBuf::from)
    };
    Ok(ConfigPaths {
        generals: get_path("generals_dir"),
        zero_hour: get_path("zero_hour_dir").or_else(|| get_path("zh_dir")),
        mods: get_path("mods_dir"),
        user_maps: get_path("user_maps_dir"),
    })
}

pub(super) fn default_config_path() -> Option<PathBuf> {
    ProjectDirs::from("org", "generals-zh", "generals-zh")
        .map(|directories| directories.config_dir().join("generals-zh.toml"))
}

pub(super) fn default_user_maps_dir() -> Option<PathBuf> {
    let documents = UserDirs::new()
        .and_then(|directories| directories.document_dir().map(Path::to_path_buf))
        .or_else(|| {
            directories::BaseDirs::new().map(|directories| directories.home_dir().join("Documents"))
        })?;
    Some(
        documents
            .join("Command and Conquer Generals Zero Hour Data")
            .join("Maps"),
    )
}
