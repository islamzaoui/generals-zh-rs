//! Reader for Westwood BIGF archives used by Generals and Zero Hour.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use memmap2::Mmap;

/// A read-only, memory-mapped BIGF archive.
#[derive(Debug)]
pub struct BigArchive {
    path: PathBuf,
    map: Mmap,
    entries: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    offset: usize,
    size: usize,
}

impl BigArchive {
    /// Opens and validates a BIGF archive.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be opened/mapped or its header,
    /// directory, names, or data ranges are malformed.
    #[allow(unsafe_code)] // The mmap API requires one audited unsafe call; see its safety rationale below.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, super::VfsError> {
        let path = path.as_ref().to_path_buf();
        let file = File::open(&path)?;
        // SAFETY: the mapping is read-only and the archive is never mutated here.
        // Callers must not modify/truncate the underlying file while this object lives.
        let map = unsafe { Mmap::map(&file)? };

        if map.len() < 16 || &map[0..4] != b"BIGF" {
            return Err(super::VfsError::InvalidBigHeader(path));
        }

        let archive_size = read_be_u32(&map, 4)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| super::VfsError::InvalidBigHeader(path.clone()))?;
        let file_count = read_be_u32(&map, 8)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| super::VfsError::InvalidBigHeader(path.clone()))?;
        let directory_offset = read_be_u32(&map, 12)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| super::VfsError::InvalidBigHeader(path.clone()))?;

        if archive_size != map.len() || directory_offset < 16 || directory_offset > archive_size {
            return Err(super::VfsError::InvalidBigHeader(path));
        }

        let mut cursor = directory_offset;
        let mut entries = BTreeMap::new();
        for _ in 0..file_count {
            let fixed_end = cursor
                .checked_add(8)
                .filter(|end| *end <= archive_size)
                .ok_or_else(|| super::VfsError::InvalidBigDirectory(path.clone()))?;
            let offset = read_be_u32(&map, cursor)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| super::VfsError::InvalidBigDirectory(path.clone()))?;
            let size = read_be_u32(&map, cursor + 4)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| super::VfsError::InvalidBigDirectory(path.clone()))?;

            let name_end = map[fixed_end..]
                .iter()
                .position(|byte| *byte == 0)
                .map(|relative| fixed_end + relative)
                .ok_or_else(|| super::VfsError::InvalidBigDirectory(path.clone()))?;
            let name = std::str::from_utf8(&map[fixed_end..name_end])
                .map_err(|_| super::VfsError::InvalidBigDirectory(path.clone()))?;
            let data_end = offset
                .checked_add(size)
                .filter(|end| *end <= archive_size)
                .ok_or_else(|| super::VfsError::InvalidBigDirectory(path.clone()))?;

            if offset < 16 || data_end > archive_size || name.is_empty() {
                return Err(super::VfsError::InvalidBigDirectory(path));
            }
            let key = super::normalize_vfs_path(name);
            if key.is_empty() || entries.insert(key, Entry { offset, size }).is_some() {
                return Err(super::VfsError::InvalidBigDirectory(path));
            }
            cursor = name_end + 1;
        }

        Ok(Self { path, map, entries })
    }

    /// Returns the archive's source path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns normalized virtual file names in deterministic order.
    pub fn file_names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Returns whether a path exists in this archive (case-insensitive).
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(&super::normalize_vfs_path(name))
    }

    /// Reads an entry as a borrowed byte slice.
    #[must_use]
    pub fn read(&self, name: &str) -> Option<&[u8]> {
        let entry = self.entries.get(&super::normalize_vfs_path(name))?;
        self.map.get(entry.offset..entry.offset + entry.size)
    }

    /// Returns the number of directory entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true when the archive has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn read_be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn reads_bigf_entry_case_insensitively() {
        let name = b"Data/Test.ini\0";
        let payload = b"hello";
        let directory_offset = 16_usize;
        let data_offset = directory_offset + 8 + name.len();
        let archive_size = data_offset + payload.len();
        let mut bytes = Vec::with_capacity(archive_size);
        bytes.extend_from_slice(b"BIGF");
        bytes.extend_from_slice(&u32::try_from(archive_size).unwrap().to_be_bytes());
        bytes.extend_from_slice(&1_u32.to_be_bytes());
        bytes.extend_from_slice(&u32::try_from(directory_offset).unwrap().to_be_bytes());
        bytes.extend_from_slice(&u32::try_from(data_offset).unwrap().to_be_bytes());
        bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
        bytes.extend_from_slice(name);
        bytes.extend_from_slice(payload);

        let path = std::env::temp_dir().join(format!(
            "sage-vfs-bigf-{}-{}.big",
            std::process::id(),
            archive_size
        ));
        {
            let mut file = File::create(&path).unwrap();
            file.write_all(&bytes).unwrap();
        }

        let archive = BigArchive::open(&path).unwrap();
        assert_eq!(archive.len(), 1);
        assert!(archive.contains("data/test.INI"));
        assert_eq!(archive.read("DATA\\TEST.ini"), Some(payload.as_slice()));
        assert_eq!(archive.file_names().collect::<Vec<_>>(), vec!["data/test.ini"]);
        drop(archive);
        std::fs::remove_file(path).unwrap();
    }
}
