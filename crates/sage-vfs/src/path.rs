//! Virtual file system path normalization.

/// Normalizes a virtual path to lowercase forward-slash form.
///
/// Empty components and current-directory components are removed. Parent
/// traversal, NUL bytes, and paths that normalize to an empty value are rejected
/// by returning an empty string.
#[must_use]
pub fn normalize_vfs_path(path: &str) -> String {
    if path.contains('\0') {
        return String::new();
    }
    let normalized = path.replace('\\', "/");
    let mut components = Vec::new();
    for component in normalized.split('/') {
        match component {
            "" | "." => {}
            ".." => return String::new(),
            value => components.push(value.to_ascii_lowercase()),
        }
    }
    components.join("/")
}
