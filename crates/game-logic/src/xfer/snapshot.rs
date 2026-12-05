//! Data structures that take part in save games, loads, and CRC checks.
//!
//! Ported from: `Core/GameEngine/Include/Common/Snapshot.h`.

use super::{Xfer, XferError};

/// One data structure that participates in save games, loads, and CRC checks.
///
/// Ported from `Core/GameEngine/Include/Common/Snapshot.h`.
pub trait Snapshot {
    /// Returns whether this snapshot takes part in the current transfer.
    ///
    /// Headless and dummy implementations return `false` to stay out of save data.
    #[must_use]
    fn is_xfer_enabled(&self) -> bool {
        true
    }

    /// Folds the "light" subset of this structure into `xfer`'s checksum.
    ///
    /// # Errors
    ///
    /// Propagates the transfer failure.
    fn crc(&mut self, xfer: &mut dyn Xfer) -> Result<(), XferError>;

    /// Saves or loads this structure, depending on `xfer`'s mode.
    ///
    /// # Errors
    ///
    /// Propagates the transfer failure.
    fn xfer(&mut self, xfer: &mut dyn Xfer) -> Result<(), XferError>;

    /// Repairs cross-references once every snapshot has been loaded.
    ///
    /// # Errors
    ///
    /// Propagates a post-processing failure.
    fn load_post_process(&mut self) -> Result<(), XferError>;
}
