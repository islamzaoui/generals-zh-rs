//! Steam and EA install-root discovery, including Steam library VDF parsing.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn steam_common_roots() -> Vec<PathBuf> {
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
        if let Some(steam_path) =
            super::windows::query_windows_registry_value(r"Software\Valve\Steam", "SteamPath")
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

pub(super) fn parse_libraryfolders_vdf(contents: &str) -> Vec<PathBuf> {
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
                            Some('\\') | None => token.push('\\'),
                            Some(other) => {
                                token.push('\\');
                                token.push(other);
                            }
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

pub(super) fn ea_games_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for variable in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(base) = env::var_os(variable) {
            roots.push(PathBuf::from(base).join("EA Games"));
        }
    }
    roots
}
