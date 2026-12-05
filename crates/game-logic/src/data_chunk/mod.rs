//! Binary data-chunk container used by `.map` files and save games.
//!
//! Ported from: GeneralsMD/Code/GameEngine/Source/Common/System/DataChunk.cpp and
//! GeneralsMD/Code/GameEngine/Include/Common/DataChunk.h.
//!
//! The on-disk layout is preserved: a `CkMp` table of contents followed by nested chunks, each
//! introduced by a `u32` symbol id, a `u16` version, and an `i32` payload size. The pinned C++
//! source writes native little-endian values on Windows; this port writes little-endian
//! explicitly so save and map files remain stable across host platforms. Save files are this
//! project's own format and are not required to load in retail builds.

mod input;
mod output;
mod parser;
#[cfg(test)]
mod tests;
mod toc;

pub use input::DataChunkReader;
pub use output::DataChunkOutput;
pub use parser::DataChunkInput;
pub use toc::DataChunkTableOfContents;

use crate::DictError;

/// Size of a chunk header: `u32` id, `u16` version, `i32` payload size.
///
/// The pinned source declares `CHUNK_HEADER_BYTES = 4` with a stale comment, then reads ten bytes
/// per header. This port uses the actual header size so truncated streams are rejected cleanly.
pub const CHUNK_HEADER_BYTES: usize = 4 + 2 + 4;

/// Metadata handed to a registered chunk parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataChunkInfo {
    /// Chunk label resolved from the table of contents.
    pub label: String,
    /// Label of the enclosing chunk, or an empty string at global scope.
    pub parent_label: String,
    /// Chunk version read from the header.
    pub version: u16,
    /// Declared payload size in bytes.
    pub data_size: u32,
}

/// Data-chunk container errors.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DataChunkError {
    /// The stream does not begin with a `CkMp` table of contents.
    #[error("stream does not start with the CkMp table of contents")]
    InvalidFileType,
    /// A read reached the end of the stream.
    #[error("unexpected end of data at byte {offset} while reading {context}")]
    UnexpectedEof {
        /// Byte offset where the read started.
        offset: usize,
        /// Description of the value being read.
        context: &'static str,
    },
    /// A read would consume more data than the current chunk declares.
    #[error("read overruns the current data chunk")]
    ChunkOverrun,
    /// A chunk header referenced a symbol id that is not in the table of contents.
    #[error("unknown data chunk symbol id {0}")]
    UnknownChunkId(u32),
    /// A dictionary key had no name-key spelling.
    #[error("name key {0} has no registered name")]
    UnknownNameKey(u32),
    /// A length-prefixed value exceeds its on-disk field width.
    #[error("{context} length {length} exceeds the {maximum}-entry on-disk limit")]
    LengthTooLong {
        /// Description of the value being written.
        context: &'static str,
        /// Requested length.
        length: usize,
        /// Maximum representable length.
        maximum: usize,
    },
    /// A dictionary value used an unrecognized type byte.
    #[error("invalid dictionary value type {0}")]
    InvalidDictType(u8),
    /// A value was read while no data chunk was open.
    #[error("read attempted with no open data chunk")]
    NoOpenChunk,
    /// The `CkMp` table of contents is malformed.
    #[error("invalid data chunk table of contents: {0}")]
    InvalidTableOfContents(&'static str),
    /// `close_data_chunk` ran without a matching `open_data_chunk`.
    #[error("close_data_chunk called without an open chunk")]
    ChunkStackUnderflow,
    /// `finish` ran while a chunk was still open.
    #[error("finish called with an open data chunk")]
    UnclosedChunk,
    /// A computed chunk or symbol size does not fit its on-disk field.
    #[error("chunk or symbol size does not fit its on-disk field")]
    SizeOverflow,
    /// A chunk header declared a negative payload size.
    #[error("negative chunk data size {0}")]
    NegativeChunkSize(i32),
    /// A dictionary exceeded the container's 16-bit pair count.
    #[error("dictionary exceeds the {0}-pair on-disk limit")]
    TooManyPairs(usize),
    /// A dictionary mutation failed while decoding.
    #[error(transparent)]
    Dict(#[from] DictError),
}

/// Bounds-checked little-endian reader over an in-memory byte slice.
pub(super) struct ByteReader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> ByteReader<'a> {
    pub(super) const fn new(data: &'a [u8]) -> Self {
        Self { data, position: 0 }
    }

    pub(super) const fn position(&self) -> usize {
        self.position
    }

    pub(super) const fn at_end(&self) -> bool {
        self.position >= self.data.len()
    }

    pub(super) const fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.position)
    }

    pub(super) fn read_exact(
        &mut self,
        count: usize,
        context: &'static str,
    ) -> Result<&'a [u8], DataChunkError> {
        let start = self.position;
        let end = start
            .checked_add(count)
            .ok_or(DataChunkError::UnexpectedEof {
                offset: start,
                context,
            })?;
        let data = self.data;
        let bytes = data.get(start..end).ok_or(DataChunkError::UnexpectedEof {
            offset: start,
            context,
        })?;
        self.position = end;
        Ok(bytes)
    }

    pub(super) fn read_u8(&mut self, context: &'static str) -> Result<u8, DataChunkError> {
        let bytes = self.read_exact(1, context)?;
        Ok(bytes[0])
    }

    pub(super) fn read_u32(&mut self, context: &'static str) -> Result<u32, DataChunkError> {
        let bytes = self.read_exact(4, context)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub(super) fn read_i32(&mut self, context: &'static str) -> Result<i32, DataChunkError> {
        let bytes = self.read_exact(4, context)?;
        Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
}

pub(super) fn write_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub(super) fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub(super) fn write_i32(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_le_bytes());
}
