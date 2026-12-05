//! `CkMp` table of contents shared by the data-chunk reader and writer.
//!
//! Ported from: GeneralsMD/Code/GameEngine/Source/Common/System/DataChunk.cpp
//! (`DataChunkTableOfContents`).
//!
//! Layout (little-endian):
//!
//! ```text
//! 'C' 'k' 'M' 'p'
//! i32  entry_count
//! repeat entry_count:
//!     u8   name_length
//!     u8[name_length] name
//!     u32  id
//! ```

use std::collections::BTreeMap;

use super::{ByteReader, DataChunkError, write_i32, write_u32};

/// Maximum number of symbols representable by the `i32` count field.
pub const MAX_TOC_ENTRIES: usize = i32::MAX as usize;
/// Maximum symbol-name length representable by the `u8` length field.
pub const MAX_TOC_NAME_LEN: usize = u8::MAX as usize;
/// File magic used by the retail map format ("Chunky height map").
pub const TOC_TAG: [u8; 4] = *b"CkMp";

/// Name-to-id symbol table written at the start of a data-chunk stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataChunkTableOfContents {
    by_id: BTreeMap<u32, String>,
    by_name: BTreeMap<String, u32>,
    next_id: u32,
    opened_for_read: bool,
}

impl Default for DataChunkTableOfContents {
    fn default() -> Self {
        Self::new()
    }
}

impl DataChunkTableOfContents {
    /// Creates an empty table whose first allocated id is one.
    #[must_use]
    pub fn new() -> Self {
        Self {
            by_id: BTreeMap::new(),
            by_name: BTreeMap::new(),
            next_id: 1,
            opened_for_read: false,
        }
    }

    /// Returns whether the table was read from a valid `CkMp` stream that contains chunks.
    #[must_use]
    pub const fn is_opened_for_read(&self) -> bool {
        self.opened_for_read
    }

    /// Returns the number of registered symbols.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// Returns whether no symbols are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// Resolves a symbol name to its id.
    #[must_use]
    pub fn get_id(&self, name: &str) -> Option<u32> {
        self.by_name.get(name).copied()
    }

    /// Resolves a symbol id to its name.
    #[must_use]
    pub fn get_name(&self, id: u32) -> Option<&str> {
        self.by_id.get(&id).map(String::as_str)
    }

    /// Iterates `(id, name)` pairs in ascending id order.
    pub fn iter(&self) -> impl Iterator<Item = (u32, &str)> + '_ {
        self.by_id.iter().map(|(&id, name)| (id, name.as_str()))
    }

    /// Returns the id for `name`, allocating the next free id when it is new.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::LengthTooLong`] for a name wider than 255 bytes and
    /// [`DataChunkError::SizeOverflow`] when the id or entry count is exhausted.
    pub fn allocate_id(&mut self, name: &str) -> Result<u32, DataChunkError> {
        if let Some(&id) = self.by_name.get(name) {
            return Ok(id);
        }
        if name.len() > MAX_TOC_NAME_LEN {
            return Err(DataChunkError::LengthTooLong {
                context: "data chunk symbol",
                length: name.len(),
                maximum: MAX_TOC_NAME_LEN,
            });
        }
        if self.by_id.len() >= MAX_TOC_ENTRIES {
            return Err(DataChunkError::SizeOverflow);
        }
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(DataChunkError::SizeOverflow)?;
        self.by_id.insert(id, name.to_owned());
        self.by_name.insert(name.to_owned(), id);
        Ok(id)
    }

    /// Appends the encoded table of contents to `out`.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::SizeOverflow`] if the entry count or a name does not fit its
    /// on-disk field.
    pub fn write(&self, out: &mut Vec<u8>) -> Result<(), DataChunkError> {
        out.extend_from_slice(&TOC_TAG);
        let count = i32::try_from(self.by_id.len()).map_err(|_| DataChunkError::SizeOverflow)?;
        write_i32(out, count);
        for (&id, name) in &self.by_id {
            let length = u8::try_from(name.len()).map_err(|_| DataChunkError::SizeOverflow)?;
            out.push(length);
            out.extend_from_slice(name.as_bytes());
            write_u32(out, id);
        }
        Ok(())
    }

    /// Reads a table of contents from the start of `reader`.
    ///
    /// A stream that does not start with [`TOC_TAG`] is treated as "not a data-chunk file"
    /// rather than a hard error, matching the upstream reader's legacy tolerance. A matching tag
    /// followed by a truncated table is rejected.
    pub(super) fn read(reader: &mut ByteReader<'_>) -> Result<Self, DataChunkError> {
        let mut toc = Self::new();
        if reader.remaining() < TOC_TAG.len() {
            return Ok(toc);
        }
        let tag = reader.read_exact(TOC_TAG.len(), "table of contents tag")?;
        if tag != TOC_TAG.as_slice() {
            return Ok(toc);
        }
        let count = reader.read_i32("table of contents entry count")?;
        if count <= 0 {
            return Ok(toc);
        }
        let count = usize::try_from(count).map_err(|_| {
            DataChunkError::InvalidTableOfContents("entry count does not fit in memory")
        })?;
        // Every entry stores at least a length byte and an id; reject absurd counts before
        // allocating or looping.
        let minimum_bytes = count
            .checked_mul(5)
            .ok_or(DataChunkError::InvalidTableOfContents(
                "entry count overflows",
            ))?;
        if minimum_bytes > reader.remaining() {
            return Err(DataChunkError::InvalidTableOfContents(
                "entry count exceeds the remaining stream",
            ));
        }

        let mut max_id = 0_u32;
        for _ in 0..count {
            let length = usize::from(reader.read_u8("symbol name length")?);
            let name = reader.read_exact(length, "symbol name")?;
            let name = std::str::from_utf8(name).map_err(|_| {
                DataChunkError::InvalidTableOfContents("symbol name is not valid UTF-8")
            })?;
            let id = reader.read_u32("symbol id")?;
            if id == 0 {
                return Err(DataChunkError::InvalidTableOfContents(
                    "symbol id zero is reserved",
                ));
            }
            // A later duplicate overwrites the earlier mapping, matching the upstream
            // prepend-and-scan behaviour where the most recently read entry wins.
            toc.by_id.insert(id, name.to_owned());
            toc.by_name.insert(name.to_owned(), id);
            max_id = max_id.max(id);
        }

        toc.next_id = max_id
            .checked_add(1)
            .ok_or(DataChunkError::InvalidTableOfContents(
                "symbol id space exhausted",
            ))?;
        toc.opened_for_read = !reader.at_end();
        Ok(toc)
    }
}

#[cfg(test)]
mod tests {
    use super::{DataChunkTableOfContents, TOC_TAG};
    use crate::data_chunk::{ByteReader, DataChunkError};

    #[test]
    fn ids_are_allocated_in_first_seen_order() {
        let mut toc = DataChunkTableOfContents::new();
        assert_eq!(toc.allocate_id("Root").unwrap(), 1);
        assert_eq!(toc.allocate_id("Child").unwrap(), 2);
        assert_eq!(toc.allocate_id("Root").unwrap(), 1);
        assert_eq!(toc.get_name(2), Some("Child"));
        assert_eq!(toc.get_id("Root"), Some(1));
        assert_eq!(toc.len(), 2);
    }

    #[test]
    fn write_and_read_round_trip() {
        let mut toc = DataChunkTableOfContents::new();
        toc.allocate_id("HeightMapData").unwrap();
        toc.allocate_id("ObjectsList").unwrap();
        let mut bytes = Vec::new();
        toc.write(&mut bytes).unwrap();
        bytes.push(0); // ensure the stream is not empty after the TOC

        let mut reader = ByteReader::new(&bytes);
        let decoded = DataChunkTableOfContents::read(&mut reader).unwrap();
        assert!(decoded.is_opened_for_read());
        assert_eq!(decoded.get_name(1), Some("HeightMapData"));
        assert_eq!(decoded.get_name(2), Some("ObjectsList"));
        assert_eq!(decoded.len(), 2);
    }

    #[test]
    fn non_ckmp_stream_is_not_a_hard_error() {
        let bytes = b"not a chunk file";
        let mut reader = ByteReader::new(bytes);
        let toc = DataChunkTableOfContents::read(&mut reader).unwrap();
        assert!(!toc.is_opened_for_read());
        assert!(toc.is_empty());
    }

    #[test]
    fn truncated_table_is_rejected() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&TOC_TAG);
        bytes.extend_from_slice(&1_i32.to_le_bytes());
        bytes.push(200); // claims a 200-byte name
        bytes.extend_from_slice(&7_u32.to_le_bytes());
        let mut reader = ByteReader::new(&bytes);
        assert!(matches!(
            DataChunkTableOfContents::read(&mut reader),
            Err(DataChunkError::UnexpectedEof { .. })
        ));
    }

    #[test]
    fn count_that_cannot_fit_is_rejected() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&TOC_TAG);
        bytes.extend_from_slice(&2_i32.to_le_bytes());
        bytes.push(5);
        bytes.extend_from_slice(b"ab");
        let mut reader = ByteReader::new(&bytes);
        assert!(matches!(
            DataChunkTableOfContents::read(&mut reader),
            Err(DataChunkError::InvalidTableOfContents(_))
        ));
    }

    #[test]
    fn absurd_entry_count_is_rejected() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&TOC_TAG);
        bytes.extend_from_slice(&i32::MAX.to_le_bytes());
        let mut reader = ByteReader::new(&bytes);
        assert!(matches!(
            DataChunkTableOfContents::read(&mut reader),
            Err(DataChunkError::InvalidTableOfContents(_))
        ));
    }
}
