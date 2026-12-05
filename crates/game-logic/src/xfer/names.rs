//! Name registries consulted by the name-based transfers.
//!
//! Ported from: `Core/GameEngine/Source/Common/System/Xfer.cpp` (`xferUpgradeMask`,
//! `xferScienceType`, `xferKindOf`), which read the global `TheUpgradeCenter`,
//! `TheScienceStore`, and the `KindOfMaskType` name tables. Phase 4 owns those registries, so the
//! transfer layer takes them as a parameter instead of reaching for a global.

/// Lookup table for the enum- and name-based transfers.
///
/// Upgrades, sciences, and kind-of bits are saved by name so that inserting an entry in the INI
/// data does not skew previously saved values.
pub trait NameSource {
    /// Returns the number of registered upgrade bits.
    fn upgrade_count(&self) -> usize;

    /// Returns the INI name of the upgrade stored at `bit`.
    fn upgrade_name(&self, bit: i32) -> Option<&str>;

    /// Returns the bit of the upgrade named `name`.
    fn find_upgrade(&self, name: &str) -> Option<i32>;

    /// Returns the INI name of `science`.
    fn science_name(&self, science: i32) -> Option<&str>;

    /// Returns the science index named `name`.
    fn find_science(&self, name: &str) -> Option<i32>;

    /// Returns the INI name of the kind-of bit `bit`.
    fn kind_of_name(&self, bit: i32) -> Option<&str>;

    /// Returns the kind-of bit named `name`.
    fn find_kind_of(&self, name: &str) -> Option<i32>;
}

/// A [`NameSource`] that knows no names.
///
/// Suitable for CRC mode, where name lookups are never performed, and as the placeholder until
/// the Phase 4 registries exist.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoNames;

impl NameSource for NoNames {
    fn upgrade_count(&self) -> usize {
        0
    }

    fn upgrade_name(&self, _bit: i32) -> Option<&str> {
        None
    }

    fn find_upgrade(&self, _name: &str) -> Option<i32> {
        None
    }

    fn science_name(&self, _science: i32) -> Option<&str> {
        None
    }

    fn find_science(&self, _name: &str) -> Option<i32> {
        None
    }

    fn kind_of_name(&self, _bit: i32) -> Option<&str> {
        None
    }

    fn find_kind_of(&self, _name: &str) -> Option<i32> {
        None
    }
}
