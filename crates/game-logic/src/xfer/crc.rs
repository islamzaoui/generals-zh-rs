//! CRC implementation of the transfer layer used by the per-frame logic checksum.
//!
//! Ported from: `Core/GameEngine/Source/Common/System/XferCRC.cpp` and
//! `Core/GameEngine/Include/Common/XferCRC.h`.
//!
//! The checksum is the upstream rolling hash rather than a standard CRC:
//! `crc = (crc << 1) + value + ((crc >> 31) & 1)`, computed over little-endian 32-bit words with
//! a final partial word assembled from the trailing bytes. `RETAIL_COMPATIBLE_CRC` is not ported,
//! so no byte swapping happens on input or output.

use sage_core::AsciiString;

use super::{Snapshot, Xfer, XferBase, XferBlockSize, XferError, XferMode};

/// Number of bytes folded into one checksum step.
const WORD_BYTES: usize = 4;

/// Folds a data structure into the running logic checksum.
#[derive(Debug, Clone)]
pub struct XferCrc {
    base: XferBase,
    crc: u32,
}

impl Default for XferCrc {
    fn default() -> Self {
        Self::new()
    }
}

impl XferCrc {
    /// Creates a checksum transfer with a zero accumulator.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: XferBase::new(XferMode::Crc),
            crc: 0,
        }
    }

    /// Returns the current checksum value.
    #[must_use]
    pub const fn crc(&self) -> u32 {
        self.crc
    }

    /// Replaces the accumulator, matching a fresh `open`.
    pub fn reset(&mut self) {
        self.crc = 0;
    }

    fn add_crc(&mut self, value: u32) {
        let carry = (self.crc >> 31) & 1;
        self.crc = self
            .crc
            .wrapping_shl(1)
            .wrapping_add(value)
            .wrapping_add(carry);
    }
}

impl Xfer for XferCrc {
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
        self.base.set_identifier(identifier);
        self.crc = 0;
        Ok(())
    }

    fn close(&mut self) -> Result<(), XferError> {
        Ok(())
    }

    fn begin_block(&mut self) -> Result<XferBlockSize, XferError> {
        Ok(0)
    }

    fn end_block(&mut self) -> Result<(), XferError> {
        Ok(())
    }

    fn skip(&mut self, _data_size: i32) -> Result<(), XferError> {
        Ok(())
    }

    fn xfer_snapshot(&mut self, snapshot: &mut dyn Snapshot) -> Result<(), XferError> {
        if !snapshot.is_xfer_enabled() {
            return Ok(());
        }
        snapshot.crc(self)
    }

    fn xfer_implementation(&mut self, data: &mut [u8]) -> Result<(), XferError> {
        let mut words = data.chunks_exact(WORD_BYTES);
        for word in &mut words {
            self.add_crc(u32::from_le_bytes([word[0], word[1], word[2], word[3]]));
        }
        let tail = words.remainder();
        if !tail.is_empty() {
            let mut value = 0_u32;
            for (index, byte) in tail.iter().enumerate() {
                value |= u32::from(*byte) << (8 * index);
            }
            self.add_crc(value);
        }
        Ok(())
    }
}
