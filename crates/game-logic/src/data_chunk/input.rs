//! Data-chunk reader and its bounds-checked read helpers.
//!
//! Ported from: GeneralsMD/Code/GameEngine/Source/Common/System/DataChunk.cpp
//! (`DataChunkReader` and the typed `DataChunkInput` read helpers). The parser registry lives in
//! the sibling `parser` module.
//!
//! The reader owns the stream bytes, matching the upstream `CachedFileInputStream` which loads a
//! whole map into memory. Chunk reads are bounds-checked against both the current chunk's declared
//! payload and the end of the stream, so malformed input produces a [`DataChunkError`] instead of
//! a panic.

use sage_core::{AsciiString, NameKey, NameKeyGenerator, UnicodeString};

use super::{ByteReader, DataChunkError, DataChunkInfo, DataChunkTableOfContents};
use crate::dict::DictDataType;
use crate::{Dict, DictValue};

/// One chunk on the open-chunk stack.
#[derive(Debug, Clone, Copy)]
struct InputChunk {
    id: u32,
    version: u16,
    data_size: u32,
    data_left: u32,
}

/// Cursor over a `CkMp` stream, with the open-chunk stack and typed read helpers.
#[derive(Debug, Clone)]
pub struct DataChunkReader {
    data: Vec<u8>,
    position: usize,
    contents: DataChunkTableOfContents,
    first_chunk_position: usize,
    stack: Vec<InputChunk>,
}

impl DataChunkReader {
    /// Opens a reader over an in-memory stream.
    ///
    /// # Errors
    ///
    /// Returns an error when a `CkMp` header is present but its table of contents is truncated or
    /// malformed. A stream without the magic is accepted with
    /// [`DataChunkReader::is_valid_file_type`] returning `false`.
    pub fn from_bytes(data: &[u8]) -> Result<Self, DataChunkError> {
        Self::from_vec(data.to_vec())
    }

    /// Opens a reader over owned stream bytes.
    ///
    /// # Errors
    ///
    /// See [`DataChunkReader::from_bytes`].
    pub fn from_vec(data: Vec<u8>) -> Result<Self, DataChunkError> {
        let mut cursor = ByteReader::new(&data);
        let contents = DataChunkTableOfContents::read(&mut cursor)?;
        let first_chunk_position = cursor.position();
        Ok(Self {
            data,
            position: first_chunk_position,
            contents,
            first_chunk_position,
            stack: Vec::new(),
        })
    }

    /// Returns the parsed table of contents.
    #[must_use]
    pub const fn table_of_contents(&self) -> &DataChunkTableOfContents {
        &self.contents
    }

    /// Returns whether the stream begins with a `CkMp` table of contents that contains chunks.
    #[must_use]
    pub const fn is_valid_file_type(&self) -> bool {
        self.contents.is_opened_for_read()
    }

    /// Rewinds to the first chunk and clears the open-chunk stack.
    pub fn reset(&mut self) {
        self.stack.clear();
        self.position = self.first_chunk_position;
    }

    /// Returns whether the cursor is at the end of the stream.
    #[must_use]
    pub fn at_end_of_file(&self) -> bool {
        self.position >= self.data.len()
    }

    /// Returns whether the innermost open chunk has been fully consumed.
    #[must_use]
    pub fn at_end_of_chunk(&self) -> bool {
        self.stack.last().is_none_or(|chunk| chunk.data_left == 0)
    }

    /// Returns whether a chunk is currently open.
    #[must_use]
    pub fn has_open_chunk(&self) -> bool {
        !self.stack.is_empty()
    }

    /// Returns the label of the innermost open chunk.
    #[must_use]
    pub fn chunk_label(&self) -> Option<&str> {
        self.stack
            .last()
            .and_then(|chunk| self.contents.get_name(chunk.id))
    }

    /// Returns the version of the innermost open chunk.
    #[must_use]
    pub fn chunk_version(&self) -> Option<u16> {
        self.stack.last().map(|chunk| chunk.version)
    }

    /// Returns the declared payload size of the innermost open chunk.
    #[must_use]
    pub fn chunk_data_size(&self) -> Option<u32> {
        self.stack.last().map(|chunk| chunk.data_size)
    }

    /// Returns the unread payload bytes remaining in the innermost open chunk.
    #[must_use]
    pub fn chunk_data_size_left(&self) -> Option<u32> {
        self.stack.last().map(|chunk| chunk.data_left)
    }

    /// Reads the next chunk header and pushes the chunk onto the stack.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::UnknownChunkId`] when the header id is absent from the table of
    /// contents, [`DataChunkError::NegativeChunkSize`] for a negative payload size, or an
    /// end-of-data error when the header or declared payload does not fit the stream.
    pub fn open_data_chunk(&mut self) -> Result<DataChunkInfo, DataChunkError> {
        let parent_label = self.chunk_label().unwrap_or("").to_owned();
        let id = self.read_header_u32("data chunk id")?;
        let version = self.read_header_u16("data chunk version")?;
        let size = self.read_header_i32("data chunk data size")?;
        if size < 0 {
            return Err(DataChunkError::NegativeChunkSize(size));
        }
        let data_size = u32::try_from(size).map_err(|_| DataChunkError::NegativeChunkSize(size))?;
        if let Some(parent) = self.stack.last() {
            if data_size > parent.data_left {
                return Err(DataChunkError::ChunkOverrun);
            }
        }
        let end =
            self.position
                .checked_add(data_size as usize)
                .ok_or(DataChunkError::UnexpectedEof {
                    offset: self.position,
                    context: "data chunk payload",
                })?;
        if end > self.data.len() {
            return Err(DataChunkError::UnexpectedEof {
                offset: self.position,
                context: "data chunk payload",
            });
        }
        let label = self
            .contents
            .get_name(id)
            .ok_or(DataChunkError::UnknownChunkId(id))?
            .to_owned();
        self.stack.push(InputChunk {
            id,
            version,
            data_size,
            data_left: data_size,
        });
        Ok(DataChunkInfo {
            label,
            parent_label,
            version,
            data_size,
        })
    }

    /// Pops the innermost open chunk, skipping any unread payload.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::ChunkStackUnderflow`] when no chunk is open.
    pub fn close_data_chunk(&mut self) -> Result<(), DataChunkError> {
        let remaining = self
            .stack
            .last()
            .ok_or(DataChunkError::ChunkStackUnderflow)?
            .data_left;
        if remaining > 0 {
            let start = self.position;
            let end =
                start
                    .checked_add(remaining as usize)
                    .ok_or(DataChunkError::UnexpectedEof {
                        offset: start,
                        context: "data chunk remainder",
                    })?;
            if end > self.data.len() {
                return Err(DataChunkError::UnexpectedEof {
                    offset: start,
                    context: "data chunk remainder",
                });
            }
            self.position = end;
            for chunk in &mut self.stack {
                chunk.data_left -= remaining;
            }
        }
        self.stack.pop();
        Ok(())
    }

    /// Reads one byte from the innermost open chunk.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::NoOpenChunk`] outside a chunk and
    /// [`DataChunkError::ChunkOverrun`] when the chunk has no bytes left.
    pub fn read_byte(&mut self) -> Result<u8, DataChunkError> {
        let bytes = self.read_bytes_in_chunk(1, "byte")?;
        Ok(bytes[0])
    }

    /// Reads a signed 32-bit integer from the innermost open chunk.
    ///
    /// # Errors
    ///
    /// See [`DataChunkReader::read_byte`].
    pub fn read_int(&mut self) -> Result<i32, DataChunkError> {
        let bytes = self.read_bytes_in_chunk(4, "integer")?;
        Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Reads a real (`f32`) from the innermost open chunk.
    ///
    /// # Errors
    ///
    /// See [`DataChunkReader::read_byte`].
    pub fn read_real(&mut self) -> Result<f32, DataChunkError> {
        let bytes = self.read_bytes_in_chunk(4, "real")?;
        Ok(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Reads `length` raw bytes from the innermost open chunk.
    ///
    /// # Errors
    ///
    /// See [`DataChunkReader::read_byte`].
    pub fn read_array_of_bytes(&mut self, length: usize) -> Result<Vec<u8>, DataChunkError> {
        Ok(self.read_bytes_in_chunk(length, "byte array")?.to_vec())
    }

    /// Reads a `u16`-length-prefixed ASCII string from the innermost open chunk.
    ///
    /// # Errors
    ///
    /// See [`DataChunkReader::read_byte`].
    pub fn read_ascii_string(&mut self) -> Result<AsciiString, DataChunkError> {
        let length = usize::from(self.read_u16_in_chunk("ASCII string length")?);
        let bytes = self.read_bytes_in_chunk(length, "ASCII string")?;
        Ok(AsciiString::from_bytes(bytes))
    }

    /// Reads a `u16`-length-prefixed UTF-16 string from the innermost open chunk.
    ///
    /// # Errors
    ///
    /// See [`DataChunkReader::read_byte`].
    pub fn read_unicode_string(&mut self) -> Result<UnicodeString, DataChunkError> {
        let length = usize::from(self.read_u16_in_chunk("Unicode string length")?);
        let byte_count = length.checked_mul(2).ok_or(DataChunkError::ChunkOverrun)?;
        let bytes = self.read_bytes_in_chunk(byte_count, "Unicode string")?;
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        Ok(UnicodeString::from_utf16(units))
    }

    /// Reads a dictionary, interning its key names into `names`.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::InvalidDictType`] for unknown value types and
    /// [`DataChunkError::UnknownChunkId`] for key ids absent from the table of contents.
    pub fn read_dict(&mut self, names: &mut NameKeyGenerator) -> Result<Dict, DataChunkError> {
        let count = usize::from(self.read_u16_in_chunk("dictionary pair count")?);
        let mut dict = Dict::with_capacity(count);
        for _ in 0..count {
            let packed = u32::from_le_bytes(self.read_int()?.to_le_bytes());
            let type_byte = (packed & 0xff) as u8;
            let key_id = packed >> 8;
            let data_type = DictDataType::from_byte(type_byte)
                .ok_or(DataChunkError::InvalidDictType(type_byte))?;
            let name = self
                .contents
                .get_name(key_id)
                .ok_or(DataChunkError::UnknownChunkId(key_id))?
                .to_owned();
            let key = names.name_to_key(&name);
            let value = match data_type {
                DictDataType::Bool => DictValue::Bool(self.read_byte()? != 0),
                DictDataType::Int => DictValue::Int(self.read_int()?),
                DictDataType::Real => DictValue::Real(self.read_real()?),
                DictDataType::AsciiString => DictValue::AsciiString(self.read_ascii_string()?),
                DictDataType::UnicodeString => {
                    DictValue::UnicodeString(self.read_unicode_string()?)
                }
                DictDataType::None => {
                    return Err(DataChunkError::InvalidDictType(type_byte));
                }
            };
            dict.set_value(key, value)?;
        }
        Ok(dict)
    }

    /// Reads a name key, interning its spelling into `names`.
    ///
    /// # Errors
    ///
    /// Returns [`DataChunkError::InvalidDictType`] when the packed type byte is not the ASCII
    /// string type, or [`DataChunkError::UnknownChunkId`] when the symbol is unknown.
    pub fn read_name_key(
        &mut self,
        names: &mut NameKeyGenerator,
    ) -> Result<NameKey, DataChunkError> {
        let packed = u32::from_le_bytes(self.read_int()?.to_le_bytes());
        let type_byte = (packed & 0xff) as u8;
        if type_byte != DictDataType::AsciiString.to_byte() {
            return Err(DataChunkError::InvalidDictType(type_byte));
        }
        let key_id = packed >> 8;
        let name = self
            .contents
            .get_name(key_id)
            .ok_or(DataChunkError::UnknownChunkId(key_id))?;
        Ok(names.name_to_key(name))
    }

    /// Consumes bytes without requiring an open chunk, decrementing every open parent.
    fn consume_raw(
        &mut self,
        count: usize,
        context: &'static str,
    ) -> Result<&[u8], DataChunkError> {
        if let Some(parent) = self.stack.last() {
            let count = u32::try_from(count).map_err(|_| DataChunkError::ChunkOverrun)?;
            if count > parent.data_left {
                return Err(DataChunkError::ChunkOverrun);
            }
        }
        let start = self.position;
        let end = start
            .checked_add(count)
            .ok_or(DataChunkError::UnexpectedEof {
                offset: start,
                context,
            })?;
        let bytes = self
            .data
            .get(start..end)
            .ok_or(DataChunkError::UnexpectedEof {
                offset: start,
                context,
            })?;
        self.position = end;
        let consumed = u32::try_from(count).map_err(|_| DataChunkError::ChunkOverrun)?;
        for chunk in &mut self.stack {
            chunk.data_left -= consumed;
        }
        Ok(bytes)
    }

    /// Requires an open chunk and consumes bytes from it.
    fn read_bytes_in_chunk(
        &mut self,
        count: usize,
        context: &'static str,
    ) -> Result<&[u8], DataChunkError> {
        if self.stack.is_empty() {
            return Err(DataChunkError::NoOpenChunk);
        }
        self.consume_raw(count, context)
    }

    fn read_header_u16(&mut self, context: &'static str) -> Result<u16, DataChunkError> {
        let bytes = self.consume_raw(2, context)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn read_header_u32(&mut self, context: &'static str) -> Result<u32, DataChunkError> {
        let bytes = self.consume_raw(4, context)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn read_header_i32(&mut self, context: &'static str) -> Result<i32, DataChunkError> {
        let bytes = self.consume_raw(4, context)?;
        Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn read_u16_in_chunk(&mut self, context: &'static str) -> Result<u16, DataChunkError> {
        let bytes = self.read_bytes_in_chunk(2, context)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }
}
