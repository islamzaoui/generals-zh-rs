//! Save implementation that writes the transfer stream into an in-memory buffer.
//!
//! Ported from: `Core/GameEngine/Source/Common/System/XferSave.cpp` and
//! `Core/GameEngine/Include/Common/XferSave.h`.
//!
//! Upstream writes to a `FILE *` opened in `w+b` mode and back-patches block sizes with `fseek`.
//! This port appends to a `Vec<u8>` and patches the recorded offsets, which produces the same
//! bytes without touching the filesystem; the caller writes the buffer to the VFS.

use sage_core::{AsciiString, UnicodeString};

use super::{Snapshot, Xfer, XferBase, XferBlockSize, XferError, XferMode};

/// Number of bytes in a block-size field.
const BLOCK_SIZE_BYTES: usize = 4;

/// Largest string a save can frame with its one-byte length header.
const MAX_SAVED_STRING_UNITS: usize = 255;

/// Transfers data into a byte buffer.
#[derive(Debug, Clone)]
pub struct XferSave {
    base: XferBase,
    buffer: Vec<u8>,
    block_stack: Vec<usize>,
    open: bool,
}

impl Default for XferSave {
    fn default() -> Self {
        Self::new()
    }
}

impl XferSave {
    /// Creates a closed save transfer.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: XferBase::new(XferMode::Save),
            buffer: Vec::new(),
            block_stack: Vec::new(),
            open: false,
        }
    }

    /// Returns whether the transfer is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Returns the bytes written so far.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.buffer
    }

    /// Consumes the transfer, returning the serialized bytes.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::BeginEndMismatch`] when a block was opened and never closed.
    pub fn finish(self) -> Result<Vec<u8>, XferError> {
        if !self.block_stack.is_empty() {
            return Err(XferError::BeginEndMismatch);
        }
        Ok(self.buffer)
    }

    fn extend(&mut self, bytes: &[u8]) -> Result<(), XferError> {
        if !self.open {
            return Err(XferError::FileNotOpen);
        }
        self.buffer.extend_from_slice(bytes);
        Ok(())
    }
}

impl Xfer for XferSave {
    fn mode(&self) -> XferMode {
        self.base.mode()
    }

    fn identifier(&self) -> &AsciiString {
        self.base.identifier()
    }

    fn options(&self) -> u32 {
        self.base.options()
    }

    fn set_options(&mut self, options: u32) {
        self.base.set_options(options);
    }

    fn clear_options(&mut self, options: u32) {
        self.base.clear_options(options);
    }

    fn open(&mut self, identifier: &str) -> Result<(), XferError> {
        if self.open {
            return Err(XferError::FileAlreadyOpen);
        }
        self.base.set_identifier(identifier);
        self.buffer.clear();
        self.block_stack.clear();
        self.open = true;
        Ok(())
    }

    fn close(&mut self) -> Result<(), XferError> {
        if !self.open {
            return Err(XferError::FileNotOpen);
        }
        self.open = false;
        self.base.clear_identifier();
        Ok(())
    }

    fn begin_block(&mut self) -> Result<XferBlockSize, XferError> {
        if !self.open {
            return Err(XferError::FileNotOpen);
        }
        self.block_stack.push(self.buffer.len());
        self.buffer.extend_from_slice(&0_i32.to_le_bytes());
        Ok(0)
    }

    fn end_block(&mut self) -> Result<(), XferError> {
        let position = self.block_stack.pop().ok_or(XferError::BeginEndMismatch)?;
        let size = self
            .buffer
            .len()
            .saturating_sub(position + BLOCK_SIZE_BYTES);
        let size = i32::try_from(size)
            .map_err(|_| XferError::InvalidParameters("block payload exceeds i32::MAX bytes"))?;
        let end = position + BLOCK_SIZE_BYTES;
        let field = self
            .buffer
            .get_mut(position..end)
            .ok_or(XferError::BeginEndMismatch)?;
        field.copy_from_slice(&size.to_le_bytes());
        Ok(())
    }

    fn skip(&mut self, data_size: i32) -> Result<(), XferError> {
        let count = usize::try_from(data_size).map_err(|_| XferError::SkipError)?;
        if !self.open {
            return Err(XferError::FileNotOpen);
        }
        // Upstream seeks forward over the `w+b` file, leaving a zero-filled hole that reads back
        // as zeros; the buffer equivalent is explicit zero padding.
        self.buffer.resize(self.buffer.len() + count, 0);
        Ok(())
    }

    fn xfer_snapshot(&mut self, snapshot: &mut dyn Snapshot) -> Result<(), XferError> {
        if !snapshot.is_xfer_enabled() {
            return Ok(());
        }
        snapshot.xfer(self)
    }

    fn xfer_implementation(&mut self, data: &mut [u8]) -> Result<(), XferError> {
        self.extend(data)
    }

    fn xfer_ascii_string(&mut self, data: &mut AsciiString) -> Result<(), XferError> {
        let bytes = data.as_bytes();
        let length = u8::try_from(bytes.len()).map_err(|_| XferError::StringError {
            context: "ASCII string",
            length: bytes.len(),
            maximum: MAX_SAVED_STRING_UNITS,
        })?;
        self.extend(&[length])?;
        self.extend(bytes)
    }

    fn xfer_unicode_string(&mut self, data: &mut UnicodeString) -> Result<(), XferError> {
        let units = data.as_utf16();
        let length = u8::try_from(units.len()).map_err(|_| XferError::StringError {
            context: "Unicode string",
            length: units.len(),
            maximum: MAX_SAVED_STRING_UNITS,
        })?;
        self.extend(&[length])?;
        for unit in units {
            self.extend(&unit.to_le_bytes())?;
        }
        Ok(())
    }
}
