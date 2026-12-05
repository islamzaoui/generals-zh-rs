//! Game installation discovery for Generals and Zero Hour.
//!
//! Discovery precedence is command-line overrides, user configuration, Windows
//! registry, then Steam/EA library scans. Archive names are inspected rather
//! than relying on one hard-coded Steam App ID.

mod config;
mod scan;
mod sources;
mod windows;

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::{AssetLocations, VfsError};

use config::{ConfigPaths, default_config_path, default_user_maps_dir, read_config};
use scan::{nested_generals_install, scan_known_install_roots};
use windows::registry_install_paths;

const GENERALS_REQUIRED_ARCHIVES: &[&str] =
    &["Textures.big", "Terrain.big", "W3D.big", "Audio.big"];
const ZERO_HOUR_REQUIRED_ARCHIVES: &[&str] = &["TexturesZH.big", "W3DZH.big", "INIZH.big"];

/// Optional explicit paths used by standalone installation discovery.
#[derive(Debug, Default, Clone)]
pub struct AssetDiscoveryOptions {
    /// Explicit Generals installation directory from --generals-dir.
    pub generals_dir: Option<PathBuf>,
    /// Explicit Zero Hour installation directory from --zh-dir.
    pub zero_hour_dir: Option<PathBuf>,
    /// Explicit mods directory from --mods-dir.
    pub mods_dir: Option<PathBuf>,
    /// Explicit user maps directory from --user-maps-dir.
    pub user_maps_dir: Option<PathBuf>,
    /// Explicit configuration path from --config.
    pub config_path: Option<PathBuf>,
}

impl AssetDiscoveryOptions {
    /// Parses supported standalone asset options from process arguments.
    ///
    /// Unknown application arguments are ignored so other subsystems can own
    /// their flags. Supported options take a separate path argument.
    ///
    /// # Errors
    ///
    /// Returns an error when a supported option is missing its path.
    pub fn from_args<I, S>(arguments: I) -> Result<Self, VfsError>
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let mut options = Self::default();
        let mut arguments = arguments.into_iter().map(Into::into);
        while let Some(argument) = arguments.next() {
            let flag = argument.to_string_lossy();
            let destination = match flag.as_ref() {
                "--generals-dir" => Some(&mut options.generals_dir),
                "--zh-dir" | "--zero-hour-dir" => Some(&mut options.zero_hour_dir),
                "--mods-dir" => Some(&mut options.mods_dir),
                "--user-maps-dir" => Some(&mut options.user_maps_dir),
                "--config" => Some(&mut options.config_path),
                _ => None,
            };
            if let Some(destination) = destination {
                let value = arguments
                    .next()
                    .ok_or_else(|| VfsError::InvalidArgument(flag.to_string()))?;
                if value.to_string_lossy().starts_with("--") {
                    return Err(VfsError::InvalidArgument(flag.to_string()));
                }
                *destination = Some(PathBuf::from(value));
            }
        }
        Ok(options)
    }

    /// Parses asset options from the current process command line.
    ///
    /// # Errors
    ///
    /// Returns an error when a supported option is missing its path.
    pub fn from_process_args() -> Result<Self, VfsError> {
        Self::from_args(env::args_os().skip(1))
    }
}

/// Discovers game paths, validates required archives, and returns mount roots.
///
/// Precedence: explicit options > generals-zh.toml > Windows registry >
/// Steam/EA installation scans. The default mods directory is ./mods, and
/// the default user maps path is the retail Documents location.
///
/// # Errors
///
/// Returns an error when configuration is malformed, either game installation
/// cannot be found, or required asset archives are missing.
pub fn discover_asset_locations(
    options: AssetDiscoveryOptions,
) -> Result<AssetLocations, VfsError> {
    let config_path = options.config_path.clone().or_else(default_config_path);
    let config = match config_path.as_deref() {
        Some(path) if path.is_file() => read_config(path)?,
        Some(path) if options.config_path.is_some() => {
            return Err(VfsError::InvalidConfig {
                path: path.to_path_buf(),
                message: "configuration file does not exist".to_string(),
            });
        }
        _ => ConfigPaths::default(),
    };

    let mut generals_dir = options.generals_dir.or(config.generals);
    let mut zero_hour_dir = options.zero_hour_dir.or(config.zero_hour);

    if generals_dir.is_none() || zero_hour_dir.is_none() {
        let (registry_generals, registry_zero_hour) = registry_install_paths();
        if generals_dir.is_none() {
            generals_dir = registry_generals;
        }
        if zero_hour_dir.is_none() {
            zero_hour_dir = registry_zero_hour;
        }
    }

    if generals_dir.is_none() || zero_hour_dir.is_none() {
        let (scanned_generals, scanned_zero_hour) = scan_known_install_roots();
        if generals_dir.is_none() {
            generals_dir = scanned_generals;
        }
        if zero_hour_dir.is_none() {
            zero_hour_dir = scanned_zero_hour;
        }
    }

    if generals_dir.is_none() {
        if let Some(zero_hour) = zero_hour_dir.as_deref() {
            generals_dir = nested_generals_install(zero_hour);
        }
    }

    let generals_dir = generals_dir
        .filter(|path| path.is_dir())
        .ok_or(VfsError::MissingGameAssets("Command & Conquer: Generals"))?;
    let zero_hour_dir =
        zero_hour_dir
            .filter(|path| path.is_dir())
            .ok_or(VfsError::MissingGameAssets(
                "Command & Conquer: Generals – Zero Hour",
            ))?;

    let current_dir = env::current_dir()?;
    let mods_dir = options
        .mods_dir
        .or(config.mods)
        .unwrap_or_else(|| current_dir.join("mods"));
    let user_maps_dir = options
        .user_maps_dir
        .or(config.user_maps)
        .or_else(|| default_user_maps_dir().filter(|path| path.is_dir()));

    let locations = AssetLocations {
        generals_dir,
        zero_hour_dir,
        mods_dir,
        user_maps_dir,
    };
    locations.validate()?;
    Ok(locations)
}

#[cfg(test)]
mod tests;
