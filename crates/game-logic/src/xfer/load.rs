//! Load implementation that reads the transfer stream from an in-memory buffer.
//!
//! Ported from: `Core/GameEngine/Source/Common/System/XferLoad.cpp` and
//! `Core/GameEngine/Include/Common/XferLoad.h`.
//!
//! Upstream reads a `FILE *` opened in `rb` mode. This port walks a byte slice with the same
//! framing; the caller supplies the bytes from the VFS.
//!
//! Upstream's `xferSnapshot` also records the snapshot in `TheGameState`'s post-processing list.
//! Storing borrowed snapshots is not expressible in safe Rust, so the post-process pass belongs to
//! the owner of the snapshot collection (`GameState`, Phase 4.9), which walks the same list and
//! calls [`Snapshot::load_post_process`] unless [`super::option::XO_NO_POST_PROCESSING`] is set.

use sage_core::{AsciiString, UnicodeString};

use super::{Snapshot, Xfer, XferBase, XferBlockSize, XferError, XferMode};

/// Number of bytes in a block-size field.
const BLOCK_SIZE_BYTES: usize = 4;

/// Transfers data out of a byte slice.
#[derive(Debug, Clone, Default)]
pub struct XferLoad {
    base: XferBase,
    data: Vec<u8>,
    position: usize,
    open: bool,
}

impl XferLoad {
    /// Creates a closed load transfer over `data`.
    #[must_use]
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            base: XferBase::new(XferMode::Load),
            data,
            position: 0,
            open: false,
        }
    }

    /// Creates a closed load transfer over borrowed bytes.
    #[must_use]
    pub fn from_bytes(data: &[u8]) -> Self {
        Self::new(data.to_vec())
    }

    /// Returns whether the transfer is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// Returns the current read offset.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// Returns whether every byte has been consumed.
    #[must_use]
    pub fn at_end(&self) -> bool {
        self.position >= self.data.len()
    }

    /// Returns the bytes that have not been read yet.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.position)
    }

    fn read(&mut self, count: usize) -> Result<&[u8], XferError> {
        if !self.open {
            return Err(XferError::FileNotOpen);
        }
        let end = self
            .position
            .checked_add(count)
            .ok_or(XferError::ReadError)?;
        let bytes = self
            .data
            .get(self.position..end)
            .ok_or(XferError::ReadError)?;
        self.position = end;
        Ok(bytes)
    }
}

impl Xfer for XferLoad {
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
        self.position = 0;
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
        // Upstream returns 0 instead of throwing when the size field cannot be read, so a caller
        // that reaches the end of a stream sees an empty block rather than an error.
        if self.read(BLOCK_SIZE_BYTES).is_err() {
            return Ok(0);
        }
        let start = self.position - BLOCK_SIZE_BYTES;
        let bytes = self
            .data
            .get(start..self.position)
            .ok_or(XferError::ReadError)?;
        Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn end_block(&mut self) -> Result<(), XferError> {
        Ok(())
    }

    fn skip(&mut self, data_size: i32) -> Result<(), XferError> {
        let count = usize::try_from(data_size).map_err(|_| XferError::SkipError)?;
        if !self.open {
            return Err(XferError::FileNotOpen);
        }
        // `fseek` accepts offsets beyond end-of-file; the following read then fails.
        self.position = self.position.saturating_add(count);
        Ok(())
    }

    fn xfer_snapshot(&mut self, snapshot: &mut dyn Snapshot) -> Result<(), XferError> {
        if !snapshot.is_xfer_enabled() {
            return Ok(());
        }
        snapshot.xfer(self)
    }

    fn xfer_implementation(&mut self, data: &mut [u8]) -> Result<(), XferError> {
        if data.is_empty() {
            return Ok(());
        }
        let bytes = self.read(data.len())?;
        data.copy_from_slice(bytes);
        Ok(())
    }

    fn xfer_ascii_string(&mut self, data: &mut AsciiString) -> Result<(), XferError> {
        let length = usize::from(self.read(1)?[0]);
        let mut bytes = vec![0_u8; length];
        if length > 0 {
            bytes.copy_from_slice(self.read(length)?);
        }
        *data = AsciiString::from_bytes(bytes);
        Ok(())
    }

    fn xfer_unicode_string(&mut self, data: &mut UnicodeString) -> Result<(), XferError> {
        let length = usize::from(self.read(1)?[0]);
        let mut units = Vec::with_capacity(length);
        if length > 0 {
            let bytes = self.read(length * 2)?;
            for chunk in bytes.chunks_exact(2) {
                units.push(u16::from_le_bytes([chunk[0], chunk[1]]));
            }
        }
        *data = UnicodeString::from_utf16(&units);
        Ok(())
    }
}
