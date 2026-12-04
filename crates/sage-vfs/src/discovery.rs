//! Game installation discovery for Generals and Zero Hour.
//!
//! Discovery precedence is command-line overrides, user configuration, Windows
//! registry, then Steam/EA library scans. Archive names are inspected rather
//! than relying on one hard-coded Steam App ID.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;

use directories::{ProjectDirs, UserDirs};
use toml_edit::{DocumentMut, Item};

use crate::{AssetLocations, VfsError};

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

#[derive(Debug, Default)]
struct ConfigPaths {
    generals_dir: Option<PathBuf>,
    zero_hour_dir: Option<PathBuf>,
    mods_dir: Option<PathBuf>,
    user_maps_dir: Option<PathBuf>,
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

    let mut generals_dir = options.generals_dir.or(config.generals_dir);
    let mut zero_hour_dir = options.zero_hour_dir.or(config.zero_hour_dir);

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
        .or(config.mods_dir)
        .unwrap_or_else(|| current_dir.join("mods"));
    let user_maps_dir = options
        .user_maps_dir
        .or(config.user_maps_dir)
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

fn read_config(path: &Path) -> Result<ConfigPaths, VfsError> {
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
        generals_dir: get_path("generals_dir"),
        zero_hour_dir: get_path("zero_hour_dir").or_else(|| get_path("zh_dir")),
        mods_dir: get_path("mods_dir"),
        user_maps_dir: get_path("user_maps_dir"),
    })
}

fn default_config_path() -> Option<PathBuf> {
    ProjectDirs::from("org", "generals-zh", "generals-zh")
        .map(|directories| directories.config_dir().join("generals-zh.toml"))
}

fn default_user_maps_dir() -> Option<PathBuf> {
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

fn nested_generals_install(zero_hour_dir: &Path) -> Option<PathBuf> {
    ["ZH_Generals", "Generals", "BaseGame"]
        .into_iter()
        .map(|name| zero_hour_dir.join(name))
        .find(|path| has_archive_set(path, GENERALS_REQUIRED_ARCHIVES))
}

fn scan_known_install_roots() -> (Option<PathBuf>, Option<PathBuf>) {
    let mut roots = steam_common_roots();
    roots.extend(ea_games_roots());
    roots.sort();
    roots.dedup();

    let mut generals = Vec::new();
    let mut zero_hour = Vec::new();
    for root in roots {
        for directory in scan_directories(&root, 4) {
            if has_archive_set(&directory, GENERALS_REQUIRED_ARCHIVES) {
                generals.push(directory.clone());
            }
            if has_archive_set(&directory, ZERO_HOUR_REQUIRED_ARCHIVES) {
                zero_hour.push(directory);
            }
        }
    }

    generals = sort_candidates(generals, false);
    zero_hour = sort_candidates(zero_hour, true);
    (generals.into_iter().next(), zero_hour.into_iter().next())
}

fn sort_candidates(mut candidates: Vec<PathBuf>, zero_hour: bool) -> Vec<PathBuf> {
    candidates.sort_by_key(|path| {
        let text = path.to_string_lossy().to_ascii_lowercase();
        let leaf = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let name_penalty = if zero_hour {
            usize::from(!leaf.contains("zero hour") && !leaf.contains("generalsmd"))
        } else {
            usize::from(leaf.contains("zero hour") || leaf.contains("generalsmd"))
        };
        (name_penalty, path.components().count(), text)
    });
    candidates.dedup();
    candidates
}

fn scan_directories(root: &Path, max_depth: usize) -> Vec<PathBuf> {
    if !root.is_dir() {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut pending = vec![(root.to_path_buf(), 0_usize)];
    while let Some((directory, depth)) = pending.pop() {
        found.push(directory.clone());
        if depth >= max_depth {
            continue;
        }
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        let mut children = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let file_type = entry.file_type().ok()?;
                if file_type.is_dir() {
                    Some(entry.path())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        children.sort();
        for child in children.into_iter().rev() {
            let name = child
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase();
            if matches!(
                name.as_str(),
                "steamapps" | "workshop" | "compatdata" | ".git" | "redist"
            ) {
                continue;
            }
            if depth == 0
                && !name.contains("generals")
                && !name.contains("command")
                && !name.contains("cnc")
            {
                continue;
            }
            pending.push((child, depth + 1));
        }
    }
    found
}

fn has_archive_set(directory: &Path, required: &[&str]) -> bool {
    if !directory.is_dir() {
        return false;
    }
    let Ok(entries) = fs::read_dir(directory) else {
        return false;
    };
    let names = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let file_type = entry.file_type().ok()?;
            if !file_type.is_file() {
                return None;
            }
            let path = entry.path();
            path.extension()
                .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("big"))
                .then(|| {
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_ascii_lowercase()
                })
        })
        .collect::<BTreeSet<_>>();
    required
        .iter()
        .all(|name| names.contains(&name.to_ascii_lowercase()))
}

fn steam_common_roots() -> Vec<PathBuf> {
    let mut steam_roots = Vec::new();
    if let Some(path) = env::var_os("STEAM_DIR").or_else(|| env::var_os("STEAM_PATH")) {
        steam_roots.push(PathBuf::from(path));
    }
    #[cfg(windows)]
    {
        for variable in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
            if let Some(base) = env::var_os(variable) {
                let base = PathBuf::from(base);
                steam_roots.push(base.join("Steam"));
                steam_roots.push(base.join("Programs").join("Steam"));
            }
        }
        if let Some(steam_path) = query_windows_registry_value(r"Software\Valve\Steam", "SteamPath")
        {
            steam_roots.push(steam_path);
        }
    }
    #[cfg(target_os = "linux")]
    if let Some(home) = env::var_os("HOME") {
        let home = PathBuf::from(home);
        steam_roots.extend([
            home.join(".steam").join("steam"),
            home.join(".local").join("share").join("Steam"),
            home.join(".var")
                .join("app")
                .join("com.valvesoftware.Steam")
                .join(".local")
                .join("share")
                .join("Steam"),
        ]);
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = env::var_os("HOME") {
        steam_roots.push(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("Steam"),
        );
    }

    let mut libraries = BTreeMap::<String, PathBuf>::new();
    for steam_root in steam_roots {
        if !steam_root.is_dir() {
            continue;
        }
        libraries.insert(path_key(&steam_root), steam_root.clone());
        let vdf = steam_root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(contents) = fs::read_to_string(vdf) {
            for library in parse_libraryfolders_vdf(&contents) {
                if library.is_dir() {
                    libraries.insert(path_key(&library), library);
                }
            }
        }
    }

    libraries
        .into_values()
        .map(|library| library.join("steamapps").join("common"))
        .filter(|common| common.is_dir())
        .collect()
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase()
}

fn parse_libraryfolders_vdf(contents: &str) -> Vec<PathBuf> {
    let tokens = vdf_tokens(contents);
    let mut paths = BTreeMap::<String, PathBuf>::new();
    for index in 0..tokens.len().saturating_sub(1) {
        let key = tokens[index].as_str();
        let value = &tokens[index + 1];
        let is_path_key = key.eq_ignore_ascii_case("path");
        let is_legacy_index = key.parse::<u32>().is_ok()
            && (value.starts_with('/') || value.contains(":\\") || value.contains(":/"));
        if is_path_key || is_legacy_index {
            let path = PathBuf::from(value);
            paths.insert(path_key(&path), path);
        }
    }
    paths.into_values().collect()
}

fn vdf_tokens(contents: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = contents.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '"' => {
                let mut token = String::new();
                while let Some(character) = chars.next() {
                    match character {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('"') => token.push('"'),
                            Some('\\') => token.push('\\'),
                            Some(other) => {
                                token.push('\\');
                                token.push(other);
                            }
                            None => token.push('\\'),
                        },
                        other => token.push(other),
                    }
                }
                tokens.push(token);
            }
            '/' if chars.peek() == Some(&'/') => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    tokens
}

fn ea_games_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for variable in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(base) = env::var_os(variable) {
            roots.push(PathBuf::from(base).join("EA Games"));
        }
    }
    roots
}

#[cfg(windows)]
fn registry_install_paths() -> (Option<PathBuf>, Option<PathBuf>) {
    let generals_key = r"SOFTWARE\Electronic Arts\EA Games\Generals";
    let zero_hour_key = r"SOFTWARE\Electronic Arts\EA Games\Command and Conquer Generals Zero Hour";
    (
        query_windows_registry_value(generals_key, "InstallPath"),
        query_windows_registry_value(zero_hour_key, "InstallPath"),
    )
}

#[cfg(windows)]
fn query_windows_registry_value(subkey: &str, value_name: &str) -> Option<PathBuf> {
    for hive in ["HKCU", "HKLM"] {
        for view in ["32", "64"] {
            let output = Command::new("reg.exe")
                .arg("query")
                .arg(format!("{hive}\\{subkey}"))
                .arg("/v")
                .arg(value_name)
                .arg(format!("/reg:{view}"))
                .output()
                .ok()?;
            if !output.status.success() {
                continue;
            }
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let value = line
                    .split_once("REG_EXPAND_SZ")
                    .or_else(|| line.split_once("REG_SZ"))
                    .map(|(_, value)| value.trim())
                    .filter(|value| !value.is_empty());
                if let Some(value) = value {
                    let path = PathBuf::from(value);
                    if path.is_dir() {
                        return Some(path);
                    }
                }
            }
        }
    }
    None
}

#[cfg(not(windows))]
fn registry_install_paths() -> (Option<PathBuf>, Option<PathBuf>) {
    (None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_detection_does_not_select_a_parent_of_two_installations() {
        let root = env::temp_dir().join(format!("sage-vfs-steam-root-{}", std::process::id()));
        let generals = root.join("Command and Conquer Generals");
        let zero_hour = root.join("Command and Conquer Generals Zero Hour");
        fs::create_dir_all(&generals).unwrap();
        fs::create_dir_all(&zero_hour).unwrap();
        for name in GENERALS_REQUIRED_ARCHIVES {
            fs::write(generals.join(name), b"").unwrap();
        }
        for name in ZERO_HOUR_REQUIRED_ARCHIVES {
            fs::write(zero_hour.join(name), b"").unwrap();
        }

        assert!(!has_archive_set(&root, GENERALS_REQUIRED_ARCHIVES));
        assert!(!has_archive_set(&root, ZERO_HOUR_REQUIRED_ARCHIVES));
        assert!(has_archive_set(&generals, GENERALS_REQUIRED_ARCHIVES));
        assert!(has_archive_set(&zero_hour, ZERO_HOUR_REQUIRED_ARCHIVES));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parses_new_and_legacy_steam_libraryfolder_formats() {
        let vdf = r#"
            "libraryfolders"
            {
                "0" { "path" "C:\\Program Files (x86)\\Steam" }
                "1" "D:\\SteamLibrary"
                "2" { "path" "E:\\Games\\Steam" "apps" { "123" "1" } }
            }
        "#;
        let paths = parse_libraryfolders_vdf(vdf);
        assert_eq!(paths.len(), 3);
        assert!(
            paths
                .iter()
                .any(|path| path.to_string_lossy().ends_with("SteamLibrary"))
        );
        assert!(
            paths
                .iter()
                .any(|path| path.to_string_lossy().ends_with("Steam"))
        );
    }

    #[test]
    fn parses_paths_section_from_config_file() {
        let path = env::temp_dir().join(format!("generals-zh-config-{}.toml", std::process::id()));
        let source = r#"
            [paths]
            generals_dir = "C:/Games/Generals"
            zero_hour_dir = "D:/Games/Zero Hour"
            mods_dir = "./mods"
            user_maps_dir = "C:/Users/Test/Documents/Maps"
        "#;
        fs::write(&path, source).unwrap();
        let parsed = read_config(&path).unwrap();
        assert_eq!(
            parsed.generals_dir,
            Some(PathBuf::from("C:/Games/Generals"))
        );
        assert_eq!(
            parsed.zero_hour_dir,
            Some(PathBuf::from("D:/Games/Zero Hour"))
        );
        assert_eq!(parsed.mods_dir, Some(PathBuf::from("./mods")));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn supported_command_line_options_preserve_path_values() {
        let options = AssetDiscoveryOptions::from_args([
            "--generals-dir",
            "C:/Games/Generals",
            "--zh-dir",
            "D:/Games/Zero Hour",
            "--mods-dir",
            "./mods",
            "--some-other-option",
        ])
        .unwrap();
        assert_eq!(
            options.generals_dir,
            Some(PathBuf::from("C:/Games/Generals"))
        );
        assert_eq!(
            options.zero_hour_dir,
            Some(PathBuf::from("D:/Games/Zero Hour"))
        );
        assert_eq!(options.mods_dir, Some(PathBuf::from("./mods")));
    }
}
