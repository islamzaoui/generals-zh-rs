//! Windows registry installation paths for Generals and Zero Hour.

use std::path::PathBuf;
#[cfg(windows)]
use std::process::Command;

#[cfg(windows)]
pub(super) fn registry_install_paths() -> (Option<PathBuf>, Option<PathBuf>) {
    let generals_key = r"SOFTWARE\Electronic Arts\EA Games\Generals";
    let zero_hour_key = r"SOFTWARE\Electronic Arts\EA Games\Command and Conquer Generals Zero Hour";
    (
        query_windows_registry_value(generals_key, "InstallPath"),
        query_windows_registry_value(zero_hour_key, "InstallPath"),
    )
}

#[cfg(windows)]
pub(super) fn query_windows_registry_value(subkey: &str, value_name: &str) -> Option<PathBuf> {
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
pub(super) fn registry_install_paths() -> (Option<PathBuf>, Option<PathBuf>) {
    (None, None)
}
