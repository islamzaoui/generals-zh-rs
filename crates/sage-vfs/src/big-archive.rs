//! BIGF archive reader for Generals asset archives.
//!
//! BIGF directory layout follows the original EA archive container: big-endian
//! archive size, file count and data-directory offset, followed by offset/size/
//! NUL-terminated filename records. BIG4 is intentionally rejected until its
//! distinct header layout is verified against the pinned upstream source.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use byteorder::{BigEndian, ByteOrder};
use memmap2::{Mmap, MmapOptions};

use crate::VfsError;

/// One file's location inside a BIGF archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BigEntry {
    /// Normalized virtual path.
    pub name: String,
    /// Byte offset from the start of the archive.
    pub offset: u32,
    /// File length in bytes.
    pub size: u32,
}

/// Memory-mapped BIGF archive with a deterministic, case-insensitive index.
#[derive(Debug)]
pub struct BigArchive {
    path: PathBuf,
    data: Mmap,
    entries: BTreeMap<String, BigEntry>,
}

impl BigArchive {
    /// Opens and validates a BIGF archive.
    ///
    /// The mapping is read-only; the file must not be modified while the
    /// archive is open.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, VfsError> {
        let path = path.as_ref();
        let file = File::open(path)?;
        // SAFETY: the mapping is read-only and owned by this object. Callers
        // must not mutate the backing archive while it remains mapped.
        let data = unsafe { MmapOptions::new().map(&file)? };

        if data.len() < 16 || &data[0..4] != b"BIGF" {
            return Err(VfsError::InvalidBigHeader(path.to_path_buf()));
        }

        let archive_size = BigEndian::read_u32(&data[4..8]) as usize;
        let file_count = BigEndian::read_u32(&data[8..12]) as usize;
        let directory_offset = BigEndian::read_u32(&data[12..16]) as usize;

        if archive_size > data.len()
            || archive_size < 16
            || directory_offset < 16
            || directory_offset > archive_size
        {
            return Err(VfsError::InvalidBigDirectory(path.to_path_buf()));
        }

        let mut cursor = 16_usize;
        let mut entries = BTreeMap::new();

        for _ in 0..file_count {
            let fixed_end = cursor.checked_add(8).ok_or_else(|| {
                VfsError::InvalidBigDirectory(path.to_path_buf())
            })?;
            if fixed_end > directory_offset {
                return Err(VfsError::InvalidBigDirectory(path.to_path_buf()));
            }

            let offset = BigEndian::read_u32(&data[cursor..cursor + 4]);
            let size = BigEndian::read_u32(&data[cursor + 4..fixed_end]);
            cursor = fixed_end;

            let name_end = data[cursor..directory_offset]
                .iter()
                .position(|byte| *byte == 0)
                .map(|relative| cursor + relative)
                .ok_or_else(|| VfsError::InvalidBigDirectory(path.to_path_buf()))?;

            let name = std::str::from_utf8(&data[cursor..name_end])
                .map_err(|_| VfsError::InvalidBigDirectory(path.to_path_buf()))?;
            cursor = name_end + 1;

            let end = (offset as usize)
                .checked_add(size as usize)
                .ok_or_else(|| VfsError::InvalidBigDirectory(path.to_path_buf()))?;
            if offset < directory_offset as u32 || end > archive_size {
                return Err(VfsError::InvalidBigDirectory(path.to_path_buf()));
            }

            let normalized = crate::normalize_vfs_path(name);
            if normalized.is_empty() || entries.contains_key(&normalized) {
                return Err(VfsError::InvalidBigDirectory(path.to_path_buf()));
            }
            entries.insert(
                normalized.clone(),
                BigEntry {
                    name: normalized,
                    offset,
                    size,
                },
            );
        }

        Ok(Self {
            path: path.to_path_buf(),
            data,
            entries,
        })
    }

    /// Returns the source archive path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the archive's indexed entries in normalized-name order.
    #[must_use]
    pub fn entries(&self) -> &BTreeMap<String, BigEntry> {
        &self.entries
    }

    /// Finds an entry by case-insensitive virtual path.
    #[must_use]
    pub fn entry(&self, name: &str) -> Option<&BigEntry> {
        self.entries.get(&crate::normalize_vfs_path(name))
    }

    /// Reads an entry as a borrowed byte slice.
    #[must_use]
    pub fn read(&self, name: &str) -> Option<&[u8]> {
        let entry = self.entry(name)?;
        let start = entry.offset as usize;
        let end = start + entry.size as usize;
        self.data.get(start..end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_bigf() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"BIGF");
        bytes.extend_from_slice(&0_u32.to_be_bytes()); // archive size
        bytes.extend_from_slice(&1_u32.to_be_bytes()); // file count
        bytes.extend_from_slice(&29_u32.to_be_bytes()); // directory offset
        bytes.extend_from_slice(&29_u32.to_be_bytes()); // entry offset
        bytes.extend_from_slice(&5_u32.to_be_bytes()); // entry size
        bytes.extend_from_slice(b"Data/Test.ini\0");
        bytes.extend_from_slice(b"hello");
        let size = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&size.to_be_bytes());
        bytes
    }

    #[test]
    fn parses_directory_and_reads_case_insensitively() {
        let path = std::env::temp_dir().join(format!(
            "sage-vfs-bigf-{}-{}.big",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::write(&path, tiny_bigf()).unwrap();
        let archive = BigArchive::open(&path).unwrap();
        assert_eq!(archive.read("data\\TEST.INI"), Some(&b"hello"[..]));
        assert_eq!(archive.entries().len(), 1);
        drop(archive);
        std::fs::remove_file(path).unwrap();
    }
}
