//! Chunk parser registry and dispatch for `CkMp` streams.
//!
//! Ported from: GeneralsMD/Code/GameEngine/Source/Common/System/DataChunk.cpp
//! (`DataChunkInput` and its parser registration).

use std::ops::{Deref, DerefMut};

use super::{DataChunkError, DataChunkInfo, DataChunkReader};

/// `CHUNK_HEADER_BYTES` as the `u32` the remaining-byte accessor returns.
const CHUNK_HEADER_BYTES_U32: u32 = 4 + 2 + 4;

/// Signature of a registered chunk parser.
pub type DataChunkParser =
    Box<dyn FnMut(&mut DataChunkInput, &DataChunkInfo) -> Result<bool, DataChunkError>>;

struct RegisteredParser {
    label: String,
    parent_label: String,
    parser: DataChunkParser,
}

/// Reader plus the parser registry used to dispatch chunks by label and enclosing scope.
///
/// Dereferences to [`DataChunkReader`], so parser callbacks call the read helpers directly. A
/// callback may call [`DataChunkInput::parse`] recursively after registering a parser for its own
/// child chunks, mirroring the upstream `ParseObjectsDataChunk` pattern.
pub struct DataChunkInput {
    reader: DataChunkReader,
    parsers: Vec<RegisteredParser>,
}

impl DataChunkInput {
    /// Opens an input stream over borrowed bytes.
    ///
    /// # Errors
    ///
    /// See [`DataChunkReader::from_bytes`].
    pub fn from_bytes(data: &[u8]) -> Result<Self, DataChunkError> {
        Ok(Self::from_reader(DataChunkReader::from_bytes(data)?))
    }

    /// Opens an input stream over owned bytes.
    ///
    /// # Errors
    ///
    /// See [`DataChunkReader::from_bytes`].
    pub fn from_vec(data: Vec<u8>) -> Result<Self, DataChunkError> {
        Ok(Self::from_reader(DataChunkReader::from_vec(data)?))
    }

    fn from_reader(reader: DataChunkReader) -> Self {
        Self {
            reader,
            parsers: Vec::new(),
        }
    }

    /// Registers a parser for `label` inside chunks whose parent is `parent_label`.
    ///
    /// Use an empty `parent_label` for global scope. When more than one parser matches, the most
    /// recently registered one wins, matching the upstream prepended-list scan.
    pub fn register_parser<F>(
        &mut self,
        label: impl Into<String>,
        parent_label: impl Into<String>,
        parser: F,
    ) where
        F: FnMut(&mut DataChunkInput, &DataChunkInfo) -> Result<bool, DataChunkError> + 'static,
    {
        self.parsers.push(RegisteredParser {
            label: label.into(),
            parent_label: parent_label.into(),
            parser: Box::new(parser),
        });
    }

    /// Parses chunks at the current scope until the stream or enclosing chunk is exhausted.
    ///
    /// Returns `false` when the stream is not a data-chunk file or a parser requests a stop.
    ///
    /// # Errors
    ///
    /// Propagates read and parser errors.
    pub fn parse(&mut self) -> Result<bool, DataChunkError> {
        if !self.reader.is_valid_file_type() {
            return Ok(false);
        }
        let parent_label = self.reader.chunk_label().unwrap_or("").to_owned();
        while !self.reader.at_end_of_file() {
            if self.reader.has_open_chunk()
                && self.reader.chunk_data_size_left().unwrap_or(0) < CHUNK_HEADER_BYTES_U32
            {
                break;
            }
            let info = self.reader.open_data_chunk()?;
            // Upstream stops after opening a zero-length trailing chunk because the stream
            // reports end-of-file immediately; mirror that edge case.
            if self.reader.at_end_of_file() {
                break;
            }
            if let Some(index) = self.find_parser(&info.label, &parent_label) {
                let mut parser =
                    std::mem::replace(&mut self.parsers[index].parser, Box::new(|_, _| Ok(false)));
                let result = parser(self, &info);
                self.parsers[index].parser = parser;
                if !result? {
                    return Ok(false);
                }
            }
            self.reader.close_data_chunk()?;
        }
        Ok(true)
    }

    fn find_parser(&self, label: &str, parent_label: &str) -> Option<usize> {
        self.parsers
            .iter()
            .rposition(|parser| parser.label == label && parser.parent_label == parent_label)
    }
}

impl Deref for DataChunkInput {
    type Target = DataChunkReader;

    fn deref(&self) -> &Self::Target {
        &self.reader
    }
}

impl DerefMut for DataChunkInput {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.reader
    }
}
