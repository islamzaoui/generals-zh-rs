//! Reader for Westwood BIG archives used by Generals and later SAGE titles.
//!
//! BIGF is the format used by the pinned Generals/Zero Hour source. BIG4 uses
//! the same 16-byte header and directory layout with a different four-byte
//! identifier; it is accepted as the documented later-SAGE variant.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use memmap2::Mmap;

const HEADER_SIZE: usize = 16;
const MAX_ARCHIVE_PATH: usize = 259;

/// A read-only, memory-mapped BIGF or BIG4 archive.
#[derive(Debug)]
pub struct BigArchive {
    path: PathBuf,
    map: Mmap,
    entries: BTreeMap<String, Entry>,
}

/// Format identifier found in the archive header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BigFormat {
    /// Original Generals / Zero Hour BIG archive.
    BigF,
    /// Later SAGE BIG archive variant.
    Big4,
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    offset: usize,
    size: usize,
}

impl BigArchive {
    /// Opens and validates a BIGF or BIG4 archive.
    ///
    /// The archive size is little-endian; the file count, first-data offset,
    /// entry offsets, and entry sizes are big-endian. Directory records begin
    /// immediately after the 16-byte header and end at the first-data offset.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be opened/mapped or its header,
    /// directory, names, or data ranges are malformed.
    #[allow(unsafe_code)] // The mmap API requires one audited unsafe call; see its safety rationale below.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, super::VfsError> {
        let path = path.as_ref().to_path_buf();
        let file = File::open(&path)?;
        // SAFETY: the mapping is read-only and this object never mutates the archive.
        // Callers must not modify/truncate the underlying file while this object lives.
        let map = unsafe { Mmap::map(&file)? };

        if map.len() < HEADER_SIZE {
            return Err(super::VfsError::InvalidBigHeader(path));
        }
        match &map[0..4] {
            b"BIGF" | b"BIG4" => {}
            _ => return Err(super::VfsError::InvalidBigHeader(path)),
        }

        let archive_size = read_le_u32(&map, 4)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| super::VfsError::InvalidBigHeader(path.clone()))?;
        let file_count = read_be_u32(&map, 8)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| super::VfsError::InvalidBigHeader(path.clone()))?;
        let first_data_offset = read_be_u32(&map, 12)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| super::VfsError::InvalidBigHeader(path.clone()))?;

        if archive_size != map.len()
            || first_data_offset < HEADER_SIZE
            || first_data_offset > archive_size
        {
            return Err(super::VfsError::InvalidBigHeader(path));
        }

        // Every directory record needs at least two big-endian u32 fields and
        // a one-byte NUL terminator. This prevents hostile counts causing
        // unbounded iteration/allocation on a tiny archive.
        if file_count > (first_data_offset - HEADER_SIZE) / 9 {
            return Err(super::VfsError::InvalidBigDirectory(path));
        }

        let mut cursor = HEADER_SIZE;
        let mut entries = BTreeMap::new();
        for _ in 0..file_count {
            let fixed_end = cursor
                .checked_add(8)
                .filter(|end| *end <= first_data_offset)
                .ok_or_else(|| super::VfsError::InvalidBigDirectory(path.clone()))?;
            let offset = read_be_u32(&map, cursor)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| super::VfsError::InvalidBigDirectory(path.clone()))?;
            let size = read_be_u32(&map, cursor + 4)
                .and_then(|value| usize::try_from(value).ok())
                .ok_or_else(|| super::VfsError::InvalidBigDirectory(path.clone()))?;

            let name_end = map[fixed_end..first_data_offset]
                .iter()
                .position(|byte| *byte == 0)
                .map(|relative| fixed_end + relative)
                .ok_or_else(|| super::VfsError::InvalidBigDirectory(path.clone()))?;
            if name_end == fixed_end || name_end - fixed_end > MAX_ARCHIVE_PATH {
                return Err(super::VfsError::InvalidBigDirectory(path));
            }
            let name = std::str::from_utf8(&map[fixed_end..name_end])
                .map_err(|_| super::VfsError::InvalidBigDirectory(path.clone()))?;
            let key = super::normalize_vfs_path(name);
            let data_end = offset
                .checked_add(size)
                .filter(|end| *end <= archive_size)
                .ok_or_else(|| super::VfsError::InvalidBigDirectory(path.clone()))?;

            if key.is_empty()
                || offset < first_data_offset
                || data_end > archive_size
                || entries.insert(key, Entry { offset, size }).is_some()
            {
                return Err(super::VfsError::InvalidBigDirectory(path));
            }
            cursor = name_end + 1;
        }

        if cursor > first_data_offset {
            return Err(super::VfsError::InvalidBigDirectory(path));
        }

        Ok(Self { path, map, entries })
    }

    /// Returns the archive's source path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the archive format identifier.
    #[must_use]
    pub fn format(&self) -> BigFormat {
        if &self.map[0..4] == b"BIG4" {
            BigFormat::Big4
        } else {
            BigFormat::BigF
        }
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
        self.map
            .get(entry.offset..entry.offset.checked_add(entry.size)?)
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

fn read_le_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_fixture(magic: [u8; 4], suffix: &str) -> (PathBuf, Vec<u8>) {
        let name = b"Data/Test.ini\0";
        let payload = b"hello";
        let first_data_offset = HEADER_SIZE + 8 + name.len();
        let archive_size = first_data_offset + payload.len();
        let mut bytes = Vec::with_capacity(archive_size);
        bytes.extend_from_slice(&magic);
        bytes.extend_from_slice(&u32::try_from(archive_size).unwrap().to_le_bytes());
        bytes.extend_from_slice(&1_u32.to_be_bytes());
        bytes.extend_from_slice(&u32::try_from(first_data_offset).unwrap().to_be_bytes());
        bytes.extend_from_slice(&u32::try_from(first_data_offset).unwrap().to_be_bytes());
        bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
        bytes.extend_from_slice(name);
        bytes.extend_from_slice(payload);

        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!(
                "sage-vfs-{suffix}-{}-{}.big",
                std::process::id(),
                archive_size
            ));
        std::fs::create_dir_all(path.parent().expect("fixture directory")).unwrap();
        let mut file = File::create(&path).unwrap();
        file.write_all(&bytes).unwrap();
        (path, payload.to_vec())
    }

    #[test]
    fn reads_bigf_entry_case_insensitively_and_uses_mixed_endianness() {
        let (path, payload) = write_fixture(*b"BIGF", "bigf");
        let archive = BigArchive::open(&path).unwrap();
        assert_eq!(archive.format(), BigFormat::BigF);
        assert_eq!(archive.len(), 1);
        assert!(archive.contains("data/test.INI"));
        assert_eq!(archive.read("DATA\\TEST.ini"), Some(payload.as_slice()));
        assert_eq!(
            archive.file_names().collect::<Vec<_>>(),
            vec!["data/test.ini"]
        );
        drop(archive);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn reads_big4_with_the_documented_shared_layout() {
        let (path, payload) = write_fixture(*b"BIG4", "big4");
        let archive = BigArchive::open(&path).unwrap();
        assert_eq!(archive.format(), BigFormat::Big4);
        assert_eq!(archive.read("data/test.ini"), Some(payload.as_slice()));
        drop(archive);
        std::fs::remove_file(path).unwrap();
    }
}
