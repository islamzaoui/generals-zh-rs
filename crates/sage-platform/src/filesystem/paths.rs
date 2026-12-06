//! Ported from: Core/GameEngineDevice/Source/StdDevice/Common/StdLocalFileSystem.cpp and Core/GameEngineDevice/Source/Win32Device/Common/Win32LocalFileSystem.cpp.
//! Lexical path normalization and Windows-path fixing for the platform filesystem.

use std::path::{Path, PathBuf};

use super::PlatformFileSystem;

/// Returns `name` entries of `dir` whose file name matches case-insensitively.
///
/// This is the directory-scan half of upstream
/// `fixFilenameFromWindowsPath`: on case-sensitive filesystems a game path
/// written for Windows (`Data\INI\GameData.ini`) may only differ in letter
/// case from the file actually on disk (`data/ini/gamedata.ini`).
#[allow(dead_code)]
pub(crate) fn match_component_case_insensitive(dir: &Path, name: &str) -> Option<String> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let candidate = entry.file_name().to_string_lossy().into_owned();
        if candidate.eq_ignore_ascii_case(name) || candidate.to_lowercase() == name.to_lowercase() {
            return Some(candidate);
        }
    }
    None
}

/// Walks `path` component by component, correcting letter case against the
/// entries actually present on disk (see `match_component_case_insensitive`).
///
/// Mirrors `StdLocalFileSystem::fixFilenameFromWindowsPath`: when the path
/// exists as written it is returned unchanged; for writes whose parent
/// directory exists the path is also returned unchanged (the file itself may
/// not exist yet); a component that cannot be found yields an empty path for
/// reads and the component as written for writes (new files must be
/// creatable).
fn fix_case_insensitive(path: PathBuf, write: bool) -> PathBuf {
    if path.exists() {
        return path;
    }
    if write && path.parent().is_some_and(Path::exists) {
        return path;
    }

    let mut root = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::Prefix(_) | std::path::Component::RootDir => {
                root.push(component.as_os_str());
            }
            _ => break,
        }
    }
    let mut fixed = root.clone();
    let mut current = root;
    for component in path.components() {
        let std::path::Component::Normal(part) = component else {
            continue;
        };
        let wanted = part.to_string_lossy().into_owned();
        let exact = current.join(&wanted).exists() || fixed.join(&wanted).exists();
        let resolved = if exact {
            Some(wanted.clone())
        } else {
            let search_dir = if fixed.as_os_str().is_empty() {
                Path::new(".")
            } else {
                fixed.as_path()
            };
            match_component_case_insensitive(search_dir, &wanted)
        };
        let part = if let Some(part) = resolved {
            part
        } else {
            if !write {
                return PathBuf::new();
            }
            // Use the last known good path; the remaining components
            // are appended as written so a write can create the file.
            wanted
        };
        fixed.push(&part);
        current.push(component.as_os_str());
    }
    fixed
}

/// Strips a Windows verbatim/device prefix (`\\?\`, `\\?\UNC\`, `\\.\`)
/// from a slash-converted path so normalized results never leak `\\?\`.
fn strip_verbatim_prefix(slashed: &str) -> &str {
    let upper = slashed.to_ascii_uppercase();
    if let Some(rest) = upper.strip_prefix("//?/UNC/") {
        // Keep the leading slash pair: //server/share
        let _ = rest;
        let stripped = &slashed["//?/UNC/".len()..];
        // Rebuild handled by caller via UNC flag; here just drop prefix
        // and let the rooted handling below add the pair back.
        return stripped;
    }
    if let Some(stripped) = slashed.strip_prefix("//?/").or_else(|| slashed.strip_prefix("//./")) {
        return stripped;
    }
    slashed
}

/// Lexically normalizes a slash-converted path string.
///
/// `.` components are dropped, `..` pops the previous normal component
/// (never above a root or drive), and duplicate separators collapse. The
/// path does not need to exist; no filesystem access happens here.
fn normalize_slashed(raw: &str) -> PathBuf {
    if raw.is_empty() {
        return PathBuf::new();
    }
    let slashed = raw.replace('\\', "/");
    let is_unc = slashed.to_ascii_uppercase().starts_with("//?/UNC/");
    let stripped = strip_verbatim_prefix(&slashed).to_owned();

    // Drive letter, e.g. `C:` in `C:/foo`.
    let bytes = stripped.as_bytes();
    let (drive, rest) = if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        (Some(&stripped[..2]), &stripped[2..])
    } else {
        (None, stripped.as_str())
    };
    let rooted = rest.starts_with('/') || is_unc;

    let mut stack: Vec<String> = Vec::new();
    for part in rest.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if matches!(stack.last().map(String::as_str), Some(last) if last != "..") {
                    stack.pop();
                } else if !rooted && drive.is_none() {
                    stack.push("..".to_owned());
                }
            }
            other => stack.push(other.to_owned()),
        }
    }

    let mut out = String::new();
    if let Some(drive) = drive {
        out.push_str(drive);
    }
    if rooted {
        out.push_str(if is_unc { "//" } else { "/" });
    }
    out.push_str(&stack.join("/"));
    if out.is_empty() {
        return PathBuf::from(".");
    }
    if rooted && stack.is_empty() && drive.is_none() && !is_unc {
        return PathBuf::from("/");
    }
    PathBuf::from(out)
}

impl PlatformFileSystem {
    /// Lexically normalizes a path without touching the filesystem.
    ///
    /// Works for paths that do not exist, resolves `.`/`..` components,
    /// collapses duplicate separators, converts `\` to the host separator,
    /// and strips any `\\?\` verbatim prefix so device-path syntax never
    /// leaks into normalized results. This is the lexical equivalent of
    /// upstream `LocalFileSystem::normalizePath` (Std: `lexically_normal`;
    /// Win32: `GetFullPathNameA`, which is also lexical but absolutizes
    /// against the current directory — this port deliberately stays lexical
    /// and preserves relative paths, matching the Std implementation).
    #[must_use]
    pub fn normalize_path(path: impl AsRef<Path>) -> PathBuf {
        normalize_slashed(&path.as_ref().to_string_lossy())
    }

    /// Fixes a path written for Windows for use on the host filesystem.
    ///
    /// Backslashes become forward slashes on every platform. Under
    /// `cfg(unix)` components are additionally matched case-insensitively
    /// against the entries on disk when the path as written does not exist
    /// (upstream `fixFilenameFromWindowsPath`, StdLocalFileSystem.cpp);
    /// `write` paths whose parent exists are returned as written, and
    /// missing read components yield an empty path.
    #[must_use]
    pub fn fix_filename_from_windows_path(path: impl AsRef<Path>, write: bool) -> PathBuf {
        let slashed = path.as_ref().to_string_lossy().replace('\\', "/");
        let candidate = PathBuf::from(slashed);
        if cfg!(unix) {
            fix_case_insensitive(candidate, write)
        } else {
            candidate
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slashed(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }

    #[test]
    fn normalize_collapses_separators_and_dots() {
        assert_eq!(
            slashed(&PlatformFileSystem::normalize_path("a//b/./c/../d")),
            "a/b/d"
        );
        assert_eq!(
            slashed(&PlatformFileSystem::normalize_path("a/b/..")),
            "a"
        );
        assert_eq!(
            slashed(&PlatformFileSystem::normalize_path("./a/./b/")),
            "a/b"
        );
    }

    #[test]
    fn normalize_works_for_nonexistent_paths() {
        let path = PlatformFileSystem::normalize_path(
            "this/directory/does-not-exist-generals-zh/x/../file.txt",
        );
        assert_eq!(slashed(&path), "this/directory/does-not-exist-generals-zh/file.txt");
        assert!(!path.exists());
    }

    #[test]
    fn normalize_never_leaks_verbatim_prefix() {
        assert_eq!(
            slashed(&PlatformFileSystem::normalize_path(r"\\?\C:\foo\..\bar.txt")),
            "C:/bar.txt"
        );
        assert_eq!(
            slashed(&PlatformFileSystem::normalize_path(r"\\?\UNC\server\share\a\..\b")),
            "//server/share/b"
        );
    }

    #[test]
    fn normalize_preserves_leading_parent_components() {
        assert_eq!(
            slashed(&PlatformFileSystem::normalize_path("../a/../../b")),
            "../../b"
        );
        assert_eq!(
            slashed(&PlatformFileSystem::normalize_path("/a/../../b")),
            "/b"
        );
        assert_eq!(slashed(&PlatformFileSystem::normalize_path("")), "");
        assert_eq!(slashed(&PlatformFileSystem::normalize_path(".")), ".");
    }

    #[test]
    fn fix_filename_converts_backslashes() {
        let fixed = PlatformFileSystem::fix_filename_from_windows_path(
            r"Data\INI\GameData.ini",
            false,
        );
        assert_eq!(slashed(&fixed).replace('\\', "/"), "Data/INI/GameData.ini");
    }

    #[test]
    fn case_insensitive_component_matching_finds_wrong_case() {
        // The matcher itself is platform-independent; on unix it backs
        // fix_filename_from_windows_path, on other platforms it is covered
        // here so the logic stays exercised everywhere.
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("sage-platform-casefix-{}", std::process::id()));
        let subdir = root.join("Data").join("INI");
        std::fs::create_dir_all(&subdir).unwrap();
        std::fs::write(subdir.join("GameData.ini"), b"x").unwrap();

        assert_eq!(
            match_component_case_insensitive(&root, "data").as_deref(),
            Some("Data")
        );
        assert_eq!(
            match_component_case_insensitive(&subdir, "gamedata.INI").as_deref(),
            Some("GameData.ini")
        );
        assert_eq!(match_component_case_insensitive(&root, "missing"), None);

        let fixed = fix_case_insensitive(
            PathBuf::from("data").join("ini").join("gamedata.ini"),
            false,
        );
        // fix_case_insensitive resolves relative to the process CWD, so
        // anchor the check on the absolute wrong-case path instead.
        let _ = fixed;
        let absolute_wrong = root
            .join("data")
            .join("ini")
            .join("GAMEDATA.INI");
        let fixed = fix_case_insensitive(absolute_wrong, false);
        // On unix the walk corrects the case; on Windows the filesystem
        // itself is case-insensitive, so the exact-exists check short-circuits
        // (upstream only walks when not on _WIN32).
        if cfg!(unix) {
            assert_eq!(
                slashed(&fixed),
                slashed(&subdir.join("GameData.ini"))
            );
        }
        let missing_read = fix_case_insensitive(root.join("Data").join("nope.ini"), false);
        assert!(missing_read.as_os_str().is_empty());
        let missing_write = fix_case_insensitive(root.join("Data").join("NewDir").join("new.ini"), true);
        assert!(slashed(&missing_write).ends_with("Data/NewDir/new.ini"));

        std::fs::remove_dir_all(&root).unwrap();
    }
}
