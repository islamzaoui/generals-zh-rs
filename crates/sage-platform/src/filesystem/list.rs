//! Ported from: Core/GameEngineDevice/Source/StdDevice/Common/StdLocalFileSystem.cpp and Core/GameEngineDevice/Source/Win32Device/Common/Win32LocalFileSystem.cpp.
//! Directory enumeration for the platform filesystem (`getFileListInDirectory`).

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use super::PlatformFileSystem;
use crate::PlatformError;

/// Normalizes a search extension: `None`, `""`, and `"*"` match every file;
/// `"ini"`, `".ini"`, and `"*.ini"` all mean the `ini` extension
/// (compared case-insensitively).
fn normalize_extension(extension: Option<&str>) -> Option<String> {
    let extension = extension?.trim();
    let extension = extension
        .strip_prefix("*.")
        .or_else(|| extension.strip_prefix('.'))
        .unwrap_or(extension)
        .trim();
    if extension.is_empty() || extension == "*" {
        None
    } else {
        Some(extension.to_ascii_lowercase())
    }
}

fn extension_matches(path: &Path, extension: Option<&str>) -> bool {
    match normalize_extension(extension) {
        None => true,
        Some(wanted) => path.extension().is_some_and(|actual| {
            actual
                .to_string_lossy()
                .eq_ignore_ascii_case(&wanted)
        }),
    }
}

fn collect(
    dir: &Path,
    extension: Option<&str>,
    recursive: bool,
    out: &mut BTreeSet<PathBuf>,
    is_root: bool,
) -> Result<(), PlatformError> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            if is_root {
                return Err(PlatformError::Io(error));
            }
            return Ok(());
        }
    };
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let is_dir = entry.file_type().is_ok_and(|ty| ty.is_dir());
        if is_dir {
            if recursive {
                subdirs.push(path);
            }
        } else if extension_matches(&path, extension) {
            out.insert(path);
        }
    }
    for subdir in subdirs {
        collect(&subdir, extension, recursive, out, false)?;
    }
    Ok(())
}

impl PlatformFileSystem {
    /// Lists the files in a directory, optionally recursing into
    /// subdirectories and filtering by extension.
    ///
    /// Mirrors `LocalFileSystem::getFileListInDirectory`: only regular files
    /// are returned, results are deduplicated (upstream keeps them in a
    /// `std::set` of filenames) and sorted for determinism. `extension`
    /// accepts `"ini"`, `".ini"`, or `"*.ini"` (case-insensitive); `None`
    /// matches every file. Symlinked directories are not followed, so a
    /// link cycle cannot loop the walk. An unreadable root directory is an
    /// error; unreadable subdirectories are skipped.
    ///
    /// # Errors
    /// Returns an error if the root directory cannot be read.
    pub fn get_file_list_in_directory(
        path: impl AsRef<Path>,
        extension: Option<&str>,
        recursive: bool,
    ) -> Result<Vec<PathBuf>, PlatformError> {
        let mut out = BTreeSet::new();
        collect(path.as_ref(), extension, recursive, &mut out, true)?;
        Ok(out.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_root(tag: &str) -> PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("sage-platform-list-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("sub").join("deep")).unwrap();
        std::fs::write(root.join("a.ini"), b"a").unwrap();
        std::fs::write(root.join("b.INI"), b"b").unwrap();
        std::fs::write(root.join("c.txt"), b"c").unwrap();
        std::fs::write(root.join("sub").join("d.ini"), b"d").unwrap();
        std::fs::write(root.join("sub").join("deep").join("e.ini"), b"e").unwrap();
        std::fs::write(root.join("sub").join("f.txt"), b"f").unwrap();
        root
    }

    fn names(paths: &[PathBuf]) -> Vec<String> {
        paths
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn lists_matching_extension_without_recursion() {
        let root = fixture_root("flat");
        let found = PlatformFileSystem::get_file_list_in_directory(&root, Some("ini"), false)
            .unwrap();
        assert_eq!(names(&found), ["a.ini", "b.INI"]);
        let found = PlatformFileSystem::get_file_list_in_directory(&root, Some("*.txt"), false)
            .unwrap();
        assert_eq!(names(&found), ["c.txt"]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn lists_recursively_and_dedupes() {
        let root = fixture_root("deep");
        let found = PlatformFileSystem::get_file_list_in_directory(&root, Some(".ini"), true)
            .unwrap();
        assert_eq!(names(&found), ["a.ini", "b.INI", "d.ini", "e.ini"]);
        let all = PlatformFileSystem::get_file_list_in_directory(&root, None, true).unwrap();
        assert_eq!(all.len(), 6);
        assert_eq!(
            PlatformFileSystem::get_file_list_in_directory(&root, None, true).unwrap(),
            all,
            "repeated listings are deterministic"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn missing_root_directory_is_an_error() {
        let missing = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp/no-such-directory-generals-zh");
        assert!(
            PlatformFileSystem::get_file_list_in_directory(missing, None, true).is_err()
        );
    }
}
