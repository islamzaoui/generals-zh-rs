//! Save, load, and CRC transfer layer used by save games, replays, and the per-frame logic CRC.
//!
//! Ported from: `Core/GameEngine/Include/Common/Xfer.h`, `XferSave.h`, `XferLoad.h`,
//! `XferCRC.h`, and `Snapshot.h`; `Core/GameEngine/Source/Common/System/Xfer.cpp`,
//! `XferSave.cpp`, `XferLoad.cpp`, `XferCRC.cpp`, and `Snapshot.cpp`.
//!
//! The upstream class hierarchy is a single `Xfer` base class with three concrete
//! implementations. This port keeps the same shape: [`Xfer`] carries every typed transfer as a
//! provided method over one primitive, and [`XferSave`], [`XferLoad`], and [`XferCrc`] supply
//! that primitive. [`Snapshot`] is the matching interface for data structures that participate in
//! saves, loads, and CRC checks.
//!
//! Deliberate deviations, all required by the port's ground rules:
//!
//! * Save and load run over in-memory buffers instead of `FILE *` handles. The serialized byte
//!   stream is unchanged: little-endian, no padding, and the same block/string framing.
//! * The retail branches (`RETAIL_COMPATIBLE_XFER_SAVE`, `RETAIL_COMPATIBLE_CRC`) are not ported.
//!   Block-size patching always happens, and the CRC never byte-swaps its input or result.
//! * Name-based transfers ([`XferExt::xfer_upgrade_mask`], [`XferExt::xfer_science_type`],
//!   [`XferExt::xfer_kind_of`]) take an explicit [`NameSource`] instead of reaching for the global
//!   `TheUpgradeCenter` / `TheScienceStore`, because Phase 4 owns those registries.
//! * [`XferExt::xfer_map_name`] performs the plain string transfer. The `GameState` real/portable
//!   map path translation is wired in with Phase 4.9, which owns `GameState`.

mod crc;
mod ext;
#[cfg(test)]
mod ext_tests;
mod load;
mod names;
mod save;
mod snapshot;
#[cfg(test)]
mod tests;
mod types;

pub use crc::XferCrc;
pub use ext::XferExt;
pub use load::XferLoad;
pub use names::{NameSource, NoNames};
pub use save::XferSave;
pub use snapshot::Snapshot;
pub use types::{
    Coord2D, Coord3D, DrawableId, ICoord2D, ICoord3D, IRegion2D, IRegion3D, ObjectId, RGBAColorInt,
    RGBAColorReal, RGBColor, RealRange, Region2D, Region3D, UPGRADE_MASK_BITS, UPGRADE_MASK_BYTES,
    UpgradeMask,
};

use sage_core::{AsciiString, UnicodeString};

/// On-disk transfer version marker (`XferVersion`, an `UnsignedByte`).
pub type XferVersion = u8;

/// Byte count of one transferred block (`XferBlockSize`, an `Int`).
pub type XferBlockSize = i32;

/// Operation an [`Xfer`] performs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum XferMode {
    /// No operation selected yet.
    #[default]
    Invalid,
    /// Write data out.
    Save,
    /// Read data in.
    Load,
    /// Fold data into the running checksum.
    Crc,
}

/// `XO_*` transfer option bits.
pub mod option {
    /// No options set.
    pub const XO_NONE: u32 = 0;
    /// Skip registering transferred snapshots for a post-load pass.
    pub const XO_NO_POST_PROCESSING: u32 = 0x0000_0001;
    /// Every option bit set.
    pub const XO_ALL: u32 = 0xFFFF_FFFF;
}

/// Transfer-layer failure, mirroring the upstream `XferStatus` enum.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum XferError {
    /// A transfer was required before the implementation was opened.
    #[error("transfer is not open")]
    FileNotOpen,
    /// The implementation is already open.
    #[error("transfer is already open")]
    FileAlreadyOpen,
    /// Reading stopped before the requested data was available.
    #[error("error reading from the transfer stream")]
    ReadError,
    /// Writing the requested data failed.
    #[error("error writing to the transfer stream")]
    WriteError,
    /// The transfer mode is [`XferMode::Invalid`].
    #[error("unknown transfer mode")]
    ModeUnknown,
    /// A skip could not be performed.
    #[error("error skipping transfer data")]
    SkipError,
    /// `end_block` ran without a matching `begin_block`, or a block was left open.
    #[error("mismatched begin_block/end_block calls")]
    BeginEndMismatch,
    /// A string exceeded the on-disk length header.
    #[error("{context} of length {length} exceeds the {maximum}-byte on-disk limit")]
    StringError {
        /// Description of the value being written.
        context: &'static str,
        /// Requested byte or code-unit length.
        length: usize,
        /// Maximum representable length.
        maximum: usize,
    },
    /// A transferred version marker is newer than the reader supports.
    #[error("transfer version {version} is newer than the supported version {current}")]
    InvalidVersion {
        /// Version found in the stream.
        version: XferVersion,
        /// Newest version the caller supports.
        current: XferVersion,
    },
    /// A value could not be represented by the transfer framing.
    #[error("invalid transfer parameters: {0}")]
    InvalidParameters(&'static str),
    /// A list that must be empty before loading was already populated.
    #[error("{0} should be empty before loading")]
    ListNotEmpty(&'static str),
    /// A name-based value referenced an unknown name.
    #[error("unknown name '{0}'")]
    UnknownString(String),
}

/// Shared state of an [`Xfer`] implementation: options, mode, and identifier.
#[derive(Debug, Clone, Default)]
pub struct XferBase {
    options: u32,
    mode: XferMode,
    identifier: AsciiString,
}

impl XferBase {
    /// Creates base state for `mode` with no options and an empty identifier.
    #[must_use]
    pub fn new(mode: XferMode) -> Self {
        Self {
            options: option::XO_NONE,
            mode,
            identifier: AsciiString::new(),
        }
    }

    /// Returns the selected mode.
    #[must_use]
    pub const fn mode(&self) -> XferMode {
        self.mode
    }

    /// Replaces the selected mode.
    pub fn set_mode(&mut self, mode: XferMode) {
        self.mode = mode;
    }

    /// Returns the option bits.
    #[must_use]
    pub const fn options(&self) -> u32 {
        self.options
    }

    /// Sets every bit in `options`.
    pub fn set_options(&mut self, options: u32) {
        self.options |= options;
    }

    /// Clears every bit in `options`.
    pub fn clear_options(&mut self, options: u32) {
        self.options &= !options;
    }

    /// Returns the stream identifier.
    #[must_use]
    pub const fn identifier(&self) -> &AsciiString {
        &self.identifier
    }

    /// Records `identifier` as the current stream identifier.
    pub fn set_identifier(&mut self, identifier: &str) {
        self.identifier.set(identifier);
    }

    /// Clears the stream identifier.
    pub fn clear_identifier(&mut self) {
        self.identifier.clear();
    }
}

/// One transfer operation over a data structure.
///
/// Every typed transfer is a provided method built on [`Xfer::xfer_implementation`], exactly as
/// `Xfer.cpp` builds them on `xferImplementation`. Implementations override the string transfers
/// because save and load frame them with a length byte while CRC hashes the raw contents.
pub trait Xfer {
    /// Returns the selected mode.
    fn mode(&self) -> XferMode;

    /// Returns the stream identifier.
    fn identifier(&self) -> &AsciiString;

    /// Returns the option bits.
    fn options(&self) -> u32;

    /// Sets every bit in `options`.
    fn set_options(&mut self, options: u32);

    /// Clears every bit in `options`.
    fn clear_options(&mut self, options: u32);

    /// Returns whether any bit in `options` is set.
    #[must_use]
    fn has_option(&self, options: u32) -> bool {
        self.options() & options != 0
    }

    /// Returns whether the transfer is writing data (`XFER_SAVE` or `XFER_CRC`).
    #[must_use]
    fn is_writing(&self) -> bool {
        matches!(self.mode(), XferMode::Save | XferMode::Crc)
    }

    /// Opens the transfer for `identifier`.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::FileAlreadyOpen`] when the transfer is already open.
    fn open(&mut self, identifier: &str) -> Result<(), XferError>;

    /// Closes the transfer.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::FileNotOpen`] when the transfer is not open.
    fn close(&mut self) -> Result<(), XferError>;

    /// Starts a length-prefixed block.
    ///
    /// Returns the block size when loading; writers and CRC return `0`, where upstream returns
    /// `XFER_OK` for the writer and `0` for CRC.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::FileNotOpen`] for a closed writer.
    fn begin_block(&mut self) -> Result<XferBlockSize, XferError>;

    /// Ends the innermost block, back-patching its size when writing.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::BeginEndMismatch`] for a writer without an open block.
    fn end_block(&mut self) -> Result<(), XferError>;

    /// Skips `data_size` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::SkipError`] for a negative or unrepresentable skip.
    fn skip(&mut self, data_size: i32) -> Result<(), XferError>;

    /// Runs `snapshot` through this transfer.
    ///
    /// # Errors
    ///
    /// Propagates the snapshot's own transfer failure.
    fn xfer_snapshot(&mut self, snapshot: &mut dyn Snapshot) -> Result<(), XferError>;

    /// Performs the primitive transfer of exactly `data.len()` bytes.
    ///
    /// # Errors
    ///
    /// Returns a read or write error from the underlying buffer.
    fn xfer_implementation(&mut self, data: &mut [u8]) -> Result<(), XferError>;

    /// Transfers a version marker, rejecting anything newer than `current`.
    ///
    /// # Errors
    ///
    /// Returns [`XferError::InvalidVersion`] when the transferred version exceeds `current`.
    fn xfer_version(
        &mut self,
        version: &mut XferVersion,
        current: XferVersion,
    ) -> Result<(), XferError> {
        self.xfer_unsigned_byte(version)?;
        if *version > current {
            return Err(XferError::InvalidVersion {
                version: *version,
                current,
            });
        }
        Ok(())
    }

    /// Transfers one byte.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_byte(&mut self, data: &mut u8) -> Result<(), XferError> {
        self.xfer_implementation(std::slice::from_mut(data))
    }

    /// Transfers one unsigned byte.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_unsigned_byte(&mut self, data: &mut u8) -> Result<(), XferError> {
        self.xfer_byte(data)
    }

    /// Transfers a boolean as a single byte, matching `sizeof(Bool) == 1`.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_bool(&mut self, data: &mut bool) -> Result<(), XferError> {
        let mut byte = u8::from(*data);
        self.xfer_byte(&mut byte)?;
        *data = byte != 0;
        Ok(())
    }

    /// Transfers a signed 32-bit integer.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_int(&mut self, data: &mut i32) -> Result<(), XferError> {
        let mut bytes = data.to_le_bytes();
        self.xfer_implementation(&mut bytes)?;
        if self.mode() == XferMode::Load {
            *data = i32::from_le_bytes(bytes);
        }
        Ok(())
    }

    /// Transfers a signed 64-bit integer.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_int64(&mut self, data: &mut i64) -> Result<(), XferError> {
        let mut bytes = data.to_le_bytes();
        self.xfer_implementation(&mut bytes)?;
        if self.mode() == XferMode::Load {
            *data = i64::from_le_bytes(bytes);
        }
        Ok(())
    }

    /// Transfers an unsigned 32-bit integer.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_unsigned_int(&mut self, data: &mut u32) -> Result<(), XferError> {
        let mut bytes = data.to_le_bytes();
        self.xfer_implementation(&mut bytes)?;
        if self.mode() == XferMode::Load {
            *data = u32::from_le_bytes(bytes);
        }
        Ok(())
    }

    /// Transfers a signed 16-bit integer.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_short(&mut self, data: &mut i16) -> Result<(), XferError> {
        let mut bytes = data.to_le_bytes();
        self.xfer_implementation(&mut bytes)?;
        if self.mode() == XferMode::Load {
            *data = i16::from_le_bytes(bytes);
        }
        Ok(())
    }

    /// Transfers an unsigned 16-bit integer.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_unsigned_short(&mut self, data: &mut u16) -> Result<(), XferError> {
        let mut bytes = data.to_le_bytes();
        self.xfer_implementation(&mut bytes)?;
        if self.mode() == XferMode::Load {
            *data = u16::from_le_bytes(bytes);
        }
        Ok(())
    }

    /// Transfers a single-precision real.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_real(&mut self, data: &mut f32) -> Result<(), XferError> {
        let mut bytes = data.to_le_bytes();
        self.xfer_implementation(&mut bytes)?;
        if self.mode() == XferMode::Load {
            *data = f32::from_le_bytes(bytes);
        }
        Ok(())
    }

    /// Transfers a double-precision real.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_double(&mut self, data: &mut f64) -> Result<(), XferError> {
        let mut bytes = data.to_le_bytes();
        self.xfer_implementation(&mut bytes)?;
        if self.mode() == XferMode::Load {
            *data = f64::from_le_bytes(bytes);
        }
        Ok(())
    }

    /// Records a human-readable label. Loads discard it, matching `xferMarkerLabel`.
    fn xfer_marker_label(&mut self, _label: &str) {}

    /// Transfers an ASCII string.
    ///
    /// The provided implementation transfers the raw Windows-1252 bytes with no length framing,
    /// which is what CRC mode hashes. Save and load override it with the `u8` length header.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_ascii_string(&mut self, data: &mut AsciiString) -> Result<(), XferError> {
        let mut bytes = data.as_bytes().to_vec();
        self.xfer_implementation(&mut bytes)?;
        if self.mode() == XferMode::Load {
            *data = AsciiString::from_bytes(bytes);
        }
        Ok(())
    }

    /// Transfers a UTF-16 string, transferring raw code units in CRC mode.
    ///
    /// # Errors
    ///
    /// Propagates the primitive transfer failure.
    fn xfer_unicode_string(&mut self, data: &mut UnicodeString) -> Result<(), XferError> {
        let mut units = data.as_utf16().to_vec();
        for unit in &mut units {
            let mut bytes = unit.to_le_bytes();
            self.xfer_implementation(&mut bytes)?;
            if self.mode() == XferMode::Load {
                *unit = u16::from_le_bytes(bytes);
            }
        }
        if self.mode() == XferMode::Load {
            *data = UnicodeString::from_utf16(&units);
        }
        Ok(())
    }
}
