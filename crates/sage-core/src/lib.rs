//! Core SAGE runtime primitives ported from `WWLib` and `GeneralsMD`.
//!
//! C++ provenance: `Core/Libraries/Source/WWVegas/WWLib/`,
//! `Core/GameEngine/Source/Common/System/`, and
//! `GeneralsMD/Code/GameEngine/Source/Common/`.

#![warn(missing_docs)]

#[path = "bit-flags.rs"]
pub mod bit_flags;
pub mod crc32;
#[path = "name-key.rs"]
pub mod name_key;
pub mod random;
pub mod strings;
pub mod subsystem;
#[path = "unicode-string.rs"]
mod unicode_string;

pub use bit_flags::BitFlags;
pub use crc32::{Crc32, crc32};
pub use name_key::{NAMEKEY_INVALID, NAMEKEY_MAX, NameKey, NameKeyGenerator};
/// Compatibility spelling used by the original `NameKeyType` typedef.
pub type NameKeyType = NameKey;
pub use random::{GameRandom, RandomStream};
pub use strings::{AsciiString, UnicodeString};
pub use subsystem::{Subsystem, SubsystemManager};

/// Core engine initialization and lifecycle errors.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    /// Generic subsystem initialization failure.
    #[error("subsystem `{subsystem}` failed to initialize: {reason}")]
    InitFailed {
        /// Subsystem name.
        subsystem: &'static str,
        /// Failure details.
        reason: String,
    },
    /// An operation was attempted in an invalid lifecycle state.
    #[error("cannot {operation} subsystems while manager is {state}")]
    InvalidLifecycleState {
        /// Lifecycle operation.
        operation: &'static str,
        /// Current manager state.
        state: &'static str,
    },
}
