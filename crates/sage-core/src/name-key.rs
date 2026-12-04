//! Retail-compatible deterministic name key allocation.
//!
//! Ported from: GeneralsMD/Code/GameEngine/Include/Common/NameKeyGenerator.h
//! and GeneralsMD/Code/GameEngine/Source/Common/NameKeyGenerator.cpp.

use std::collections::BTreeMap;

/// Invalid name key; valid keys begin at one in the retail game.
pub const NAMEKEY_INVALID: u32 = 0;
/// Maximum valid retail name-key ordinal (`NAMEKEY_MAX` in the pinned source).
pub const NAMEKEY_MAX: u32 = 1 << 23;

/// Stable 32-bit wrapper for the game's name-key ordinal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct NameKey(pub u32);

impl NameKey {
    /// Invalid/unassigned key.
    pub const INVALID: Self = Self(NAMEKEY_INVALID);
    /// Returns whether this key refers to an allocated name.
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.0 != NAMEKEY_INVALID
    }
}

/// Name-to-ID registry matching case-sensitive and lowercase C++ lookup paths.
#[derive(Debug, Default, Clone)]
pub struct NameKeyGenerator {
    by_name: BTreeMap<String, NameKey>,
    names: Vec<String>,
    next_id: u32,
}

impl NameKeyGenerator {
    /// Creates an uninitialized name-key registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all names and returns the registry to its uninitialized state.
    pub fn clear(&mut self) {
        self.by_name.clear();
        self.names.clear();
        self.next_id = NAMEKEY_INVALID;
    }

    /// Initializes (or resets) the registry; the first valid ID becomes one.
    pub fn init(&mut self) {
        self.clear();
        self.next_id = 1;
    }

    /// Resets the registry to an empty initialized state.
    pub fn reset(&mut self) {
        self.init();
    }

    /// Returns whether init has established the first valid key ID.
    #[must_use]
    pub const fn is_initialized(&self) -> bool {
        self.next_id != NAMEKEY_INVALID
    }

    /// Interns a case-sensitive name, preserving its exact spelling.
    ///
    /// # Panics
    ///
    /// Panics if the retail name-key ordinal range is exhausted.
    pub fn name_to_key(&mut self, name: &str) -> NameKey {
        self.intern(name)
    }

    /// Interns a name after ASCII-lowercasing it, preserving retail
    /// `nameToLowercaseKey` semantics.
    ///
    /// # Panics
    ///
    /// Panics if the 24-bit retail key space is exhausted.
    pub fn name_to_lowercase_key(&mut self, name: &str) -> NameKey {
        self.intern(&name.to_ascii_lowercase())
    }

    /// Resolves a key to its stored spelling.
    #[must_use]
    pub fn key_to_name(&self, key: NameKey) -> Option<&str> {
        if !key.is_valid() {
            return None;
        }
        usize::try_from(key.0 - 1)
            .ok()
            .and_then(|index| self.names.get(index))
            .map(String::as_str)
    }

    /// Returns the next ID that would be assigned.
    #[must_use]
    pub const fn next_id(&self) -> u32 {
        self.next_id
    }

    /// Verifies the retail startup invariant for the next key ID.
    #[must_use]
    pub const fn verify_next_id(&self, expected: u32) -> bool {
        self.next_id == expected
    }

    /// Inserts the three Zero Hour compatibility names used by the retail startup CRC path.
    pub fn sync_zero_hour_retail_keys(&mut self) -> [NameKey; 3] {
        [
            self.name_to_lowercase_key("Data\\English\\Language9x.ini"),
            self.name_to_lowercase_key("Data\\Audio\\Tracks\\English\\GLA_02.mp3"),
            self.name_to_lowercase_key("Data\\Audio\\Tracks\\GLA_02.mp3"),
        ]
    }

    fn intern(&mut self, name: &str) -> NameKey {
        assert_ne!(
            self.next_id, NAMEKEY_INVALID,
            "NameKeyGenerator::init must run before name interning"
        );
        if let Some(key) = self.by_name.get(name) {
            return *key;
        }
        assert!(
            self.next_id <= NAMEKEY_MAX,
            "retail name-key ordinal range exhausted"
        );
        let key = NameKey(self.next_id);
        self.next_id += 1;
        let owned = name.to_owned();
        self.names.push(owned.clone());
        self.by_name.insert(owned, key);
        key
    }
}

#[cfg(test)]
mod tests {
    use super::{NAMEKEY_INVALID, NameKey, NameKeyGenerator};

    #[test]
    fn ids_start_at_one_and_case_sensitive_lookup_is_distinct() {
        let mut names = NameKeyGenerator::new();
        names.init();
        let first = names.name_to_key("PlayerOne");
        assert_eq!(first, NameKey(1));
        assert_eq!(names.name_to_key("PlayerOne"), first);
        assert_eq!(names.name_to_key("playerone"), NameKey(2));
        assert_eq!(names.key_to_name(first), Some("PlayerOne"));
        assert_eq!(names.key_to_name(NameKey(NAMEKEY_INVALID)), None);
    }

    #[test]
    fn lowercase_lookup_canonicalizes_and_reuses_ids() {
        let mut names = NameKeyGenerator::new();
        names.init();
        let key = names.name_to_lowercase_key("Data\\INI\\GameData.ini");
        assert_eq!(key, NameKey(1));
        assert_eq!(names.name_to_key("data\\ini\\gamedata.ini"), key);
        assert_eq!(names.key_to_name(key), Some("data\\ini\\gamedata.ini"));
    }

    #[test]
    fn maximum_retail_ordinal_is_allocated_inclusively() {
        let mut names = NameKeyGenerator::new();
        names.init();
        names.next_id = super::NAMEKEY_MAX;
        assert_eq!(names.name_to_key("last-valid"), NameKey(super::NAMEKEY_MAX));
        assert_eq!(names.next_id(), super::NAMEKEY_MAX + 1);
    }

    #[test]
    fn reset_restarts_id_allocation_and_retail_sync_is_stable() {
        let mut names = NameKeyGenerator::new();
        names.init();
        assert_eq!(
            names.sync_zero_hour_retail_keys().map(|key| key.0),
            [1, 2, 3]
        );
        names.reset();
        assert_eq!(names.name_to_key("new"), NameKey(1));
        assert!(names.verify_next_id(2));
    }
}
