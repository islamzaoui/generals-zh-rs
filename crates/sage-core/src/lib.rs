//! Core SAGE runtime primitives (`WWLib`, `NameKeyGenerator`, `CRC32`, `GameRandom`).

#![warn(missing_docs)]

pub mod crc32;

use std::collections::BTreeMap;

/// Lifecycle interface shared by SAGE engine subsystems (`SubsystemInterface`).
pub trait Subsystem {
    /// Human-readable subsystem name for diagnostics.
    fn name(&self) -> &'static str;

    /// Initialize subsystem state.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError`] when subsystem initialization fails.
    fn init(&mut self) -> Result<(), CoreError>;

    /// Per-frame or per-tick update.
    fn update(&mut self) {}

    /// Reset state between matches.
    fn reset(&mut self) {}
}

/// Core engine errors.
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
}

/// Interned case-insensitive name key (`NameKeyType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NameKey(pub u32);

/// Deterministic name-key registry matching `NameKeyGenerator`.
#[derive(Debug, Default)]
pub struct NameKeyGenerator {
    map: BTreeMap<String, NameKey>,
    names: Vec<String>,
}

impl NameKeyGenerator {
    /// Interns a name (ASCII case-folded) and returns its stable `NameKey`.
    ///
    /// # Panics
    ///
    /// Panics if the registry grows beyond the representable `u32` key space.
    pub fn name_to_key(&mut self, name: &str) -> NameKey {
        let normalized = name.to_ascii_lowercase();
        if let Some(&key) = self.map.get(&normalized) {
            return key;
        }
        let key = NameKey(
            u32::try_from(self.names.len()).expect("name-key registry exceeds u32 capacity"),
        );
        self.names.push(normalized.clone());
        self.map.insert(normalized, key);
        key
    }

    /// Resolves a `NameKey` back to its normalized string.
    #[must_use]
    pub fn key_to_name(&self, key: NameKey) -> Option<&str> {
        usize::try_from(key.0)
            .ok()
            .and_then(|index| self.names.get(index))
            .map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_keys_are_case_insensitive_and_stable() {
        let mut names = NameKeyGenerator::default();
        let first = names.name_to_key("PlayerOne");
        let same = names.name_to_key("playerone");

        assert_eq!(first, same);
        assert_eq!(names.key_to_name(first), Some("playerone"));
        assert_eq!(names.name_to_key("PlayerTwo"), NameKey(1));
    }

    #[test]
    fn unknown_name_key_returns_none() {
        let names = NameKeyGenerator::default();
        assert_eq!(names.key_to_name(NameKey(99)), None);
    }
}
