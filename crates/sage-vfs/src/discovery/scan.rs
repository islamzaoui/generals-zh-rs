//! Filesystem scanning for installation directories with the required archives.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::sources::{ea_games_roots, steam_common_roots};
use super::{GENERALS_REQUIRED_ARCHIVES, ZERO_HOUR_REQUIRED_ARCHIVES};

pub(super) fn nested_generals_install(zero_hour_dir: &Path) -> Option<PathBuf> {
    ["ZH_Generals", "Generals", "BaseGame"]
        .into_iter()
        .map(|name| zero_hour_dir.join(name))
        .find(|path| has_archive_set(path, GENERALS_REQUIRED_ARCHIVES))
}

pub(super) fn scan_known_install_roots() -> (Option<PathBuf>, Option<PathBuf>) {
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

pub(super) fn has_archive_set(directory: &Path, required: &[&str]) -> bool {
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
