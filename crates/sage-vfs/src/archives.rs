//! Recursive BIG archive discovery in sorted mount order.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::VfsError;

pub(crate) fn sorted_big_archives(directory: &Path) -> Result<Vec<PathBuf>, VfsError> {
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
