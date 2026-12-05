//! Streaming data-chunk writer.
//!
//! Ported from: GeneralsMD/Code/GameEngine/Source/Common/System/DataChunk.cpp
//! (`DataChunkOutput`).
//!
//! Chunks are buffered in memory; `finish` prepends the table of contents and returns the
//! complete stream. The upstream implementation writes payloads to a temporary file and patches
//! the size fields in place, which this port does with a `Vec<u8>` and recorded offsets.

use sage_core::{AsciiString, NameKey, NameKeyGenerator, UnicodeString};

use super::{DataChunkError, DataChunkTableOfContents, write_i32, write_u16, write_u32};
use crate::dict::DictDataType;
use crate::{Dict, DictValue};

/// One chunk whose payload size has not been back-patched yet.
#[derive(Debug, Clone, Copy)]
struct OutputChunk {
    /// Offset of the `i32` payload-size placeholder.
    size_position: usize,
}

/// Builds a `CkMp` data-chunk stream.
#[derive(Debug, Clone, Default)]
pub struct DataChunkOutput {
    contents: DataChunkTableOfContents,
    buffer: Vec<u8>,
    stack: Vec<OutputChunk>,
}

impl DataChunkOutput {
    /// Creates an empty writer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the table of contents accumulated so far.
    #[must_use]
    pub const fn table_of_contents(&self) -> &DataChunkTableOfContents {
        &self.contents
    }

    /// Opens a chunk and writes its header with a placeholder payload size.
    ///
    /// # Errors
    ///
    /// Returns an error when the symbol name or id cannot be represented on disk.
    pub fn open_data_chunk(&mut self, name: &str, version: u16) -> Result<(), DataChunkError> {
        let id = self.contents.allocate_id(name)?;
        write_u32(&mut self.buffer, id);
        write_u16(&mut self.buffer, version);
        let size_position = self.buffer.len();
        write_i32(&mut self.buffer, 0);
        self.stack.push(OutputChunk { size_position });
        Ok(())
    }

    /// Closes the innermost open chunk and patches its payload size.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::ChunkStackUnderflow`] when no chunk is open, or
    /// [`DataChunkError::SizeOverflow`] when the payload exceeds `i32::MAX` bytes.
    pub fn close_data_chunk(&mut self) -> Result<(), DataChunkError> {
        let chunk = self
            .stack
            .pop()
            .ok_or(DataChunkError::ChunkStackUnderflow)?;
        let start = chunk
            .size_position
            .checked_add(4)
            .ok_or(DataChunkError::SizeOverflow)?;
        let size = self
            .buffer
            .len()
            .checked_sub(start)
            .ok_or(DataChunkError::SizeOverflow)?;
        let size = i32::try_from(size).map_err(|_| DataChunkError::SizeOverflow)?;
        let end = chunk
            .size_position
            .checked_add(4)
            .ok_or(DataChunkError::SizeOverflow)?;
        self.buffer
            .get_mut(chunk.size_position..end)
            .ok_or(DataChunkError::SizeOverflow)?
            .copy_from_slice(&size.to_le_bytes());
        Ok(())
    }

    /// Finishes the stream, returning the table of contents followed by the payload.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::UnclosedChunk`] when a chunk was opened but not closed.
    pub fn finish(mut self) -> Result<Vec<u8>, DataChunkError> {
        if !self.stack.is_empty() {
            return Err(DataChunkError::UnclosedChunk);
        }
        let mut out = Vec::with_capacity(self.buffer.len() + 16);
        self.contents.write(&mut out)?;
        out.append(&mut self.buffer);
        Ok(out)
    }

    /// Appends a real (`f32`) value.
    pub fn write_real(&mut self, value: f32) {
        self.buffer.extend_from_slice(&value.to_le_bytes());
    }

    /// Appends a signed 32-bit integer.
    pub fn write_int(&mut self, value: i32) {
        write_i32(&mut self.buffer, value);
    }

    /// Appends a single byte.
    pub fn write_byte(&mut self, value: u8) {
        self.buffer.push(value);
    }

    /// Appends raw bytes.
    pub fn write_array_of_bytes(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// Appends a `u16`-length-prefixed ASCII string.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::LengthTooLong`] for strings longer than 65,535 bytes.
    pub fn write_ascii_string(&mut self, value: &AsciiString) -> Result<(), DataChunkError> {
        let bytes = value.as_bytes();
        let length = u16::try_from(bytes.len()).map_err(|_| DataChunkError::LengthTooLong {
            context: "ASCII string",
            length: bytes.len(),
            maximum: usize::from(u16::MAX),
        })?;
        write_u16(&mut self.buffer, length);
        self.buffer.extend_from_slice(bytes);
        Ok(())
    }

    /// Appends a `u16`-length-prefixed UTF-16 string.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::LengthTooLong`] for strings longer than 65,535 code units.
    pub fn write_unicode_string(&mut self, value: &UnicodeString) -> Result<(), DataChunkError> {
        let units = value.as_utf16();
        let length = u16::try_from(units.len()).map_err(|_| DataChunkError::LengthTooLong {
            context: "Unicode string",
            length: units.len(),
            maximum: usize::from(u16::MAX),
        })?;
        write_u16(&mut self.buffer, length);
        for unit in units {
            self.buffer.extend_from_slice(&unit.to_le_bytes());
        }
        Ok(())
    }

    /// Appends a name key encoded as a table-of-contents id plus the ASCII-string type byte.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::UnknownNameKey`] when `names` has no spelling for `key`.
    pub fn write_name_key(
        &mut self,
        key: NameKey,
        names: &NameKeyGenerator,
    ) -> Result<(), DataChunkError> {
        let name = names
            .key_to_name(key)
            .ok_or(DataChunkError::UnknownNameKey(key.0))?;
        let id = self.contents.allocate_id(name)?;
        self.write_key_and_type(id, DictDataType::AsciiString.to_byte())
    }

    /// Appends a dictionary as a `u16` pair count followed by typed key/value pairs.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::TooManyPairs`] for dictionaries with more than 65,535 pairs and
    /// [`DataChunkError::UnknownNameKey`] for keys without a registered spelling.
    pub fn write_dict(
        &mut self,
        dict: &Dict,
        names: &NameKeyGenerator,
    ) -> Result<(), DataChunkError> {
        let count = u16::try_from(dict.pair_count())
            .map_err(|_| DataChunkError::TooManyPairs(dict.pair_count()))?;
        write_u16(&mut self.buffer, count);
        for (key, value) in dict.iter() {
            let name = names
                .key_to_name(key)
                .ok_or(DataChunkError::UnknownNameKey(key.0))?;
            let id = self.contents.allocate_id(name)?;
            self.write_key_and_type(id, value.data_type().to_byte())?;
            match value {
                DictValue::Bool(value) => self.buffer.push(u8::from(*value)),
                DictValue::Int(value) => write_i32(&mut self.buffer, *value),
                DictValue::Real(value) => self.buffer.extend_from_slice(&value.to_le_bytes()),
                DictValue::AsciiString(value) => self.write_ascii_string(value)?,
                DictValue::UnicodeString(value) => self.write_unicode_string(value)?,
            }
        }
        Ok(())
    }

    /// Writes the packed `(id << 8) | type` word shared by dictionaries and name keys.
    fn write_key_and_type(&mut self, id: u32, type_byte: u8) -> Result<(), DataChunkError> {
        // The upstream value is a signed `Int`, so the id must fit in the upper 24 bits.
        if id > (i32::MAX as u32) >> 8 {
            return Err(DataChunkError::SizeOverflow);
        }
        let packed = (id << 8) | u32::from(type_byte);
        write_i32(&mut self.buffer, i32::from_le_bytes(packed.to_le_bytes()));
        Ok(())
    }
}
