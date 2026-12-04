//! Core SAGE runtime primitives (`WWLib`, `NameKeyGenerator`, `CRC32`, `GameRandom`).

#![warn(missing_docs)]

use std::collections::BTreeMap;

/// Lifecycle interface shared by SAGE engine subsystems (`SubsystemInterface`).
pub trait Subsystem {
    /// Human-readable subsystem name for diagnostics.
    fn name(&self) -> &'static str;

    /// Initialize subsystem state.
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
    pub fn name_to_key(&mut self, name: &str) -> NameKey {
        let normalized = name.to_ascii_lowercase();
        if let Some(&key) = self.map.get(&normalized) {
            return key;
        }
        let key = NameKey(self.names.len() as u32);
        self.names.push(normalized.clone());
        self.map.insert(normalized, key);
        key
    }

    /// Resolves a `NameKey` back to its normalized string.
    #[must_use]
    pub fn key_to_name(&self, key: NameKey) -> Option<&str> {
        self.names.get(key.0 as usize).map(String::as_str)
    }
}
