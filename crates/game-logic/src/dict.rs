//! Typed key/value property bag used by map objects, modules, and save data.
//!
//! Ported from: Core/GameEngine/Source/Common/Dict.cpp and
//! Core/GameEngine/Include/Common/Dict.h.
//!
//! The original class keeps its pairs sorted by the packed `(NameKeyType, DataType)` key and
//! binary-searches them. A single key only ever holds one type at a time, so a `BTreeMap` keyed
//! by [`NameKey`] reproduces the same deterministic iteration order while remaining safe Rust.
//! The reference-counted copy-on-write storage in C++ is an implementation detail; cloning here
//! deep-copies the map and has no observable difference.

use std::collections::BTreeMap;

use sage_core::{AsciiString, NameKey, UnicodeString};

/// Maximum number of pairs a dictionary can hold (`Dict::MAX_LEN` upstream).
pub const DICT_MAX_LEN: usize = 32_767;

/// Value type stored for a dictionary key.
///
/// The discriminants match the upstream `Dict::DataType` enum, which the data-chunk format
/// stores in the low byte of each serialized key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DictDataType {
    /// Returned by lookups when the key is absent or the index is out of range.
    #[default]
    None = -1,
    /// Boolean value.
    Bool = 0,
    /// Signed 32-bit integer.
    Int = 1,
    /// Single-precision real.
    Real = 2,
    /// Windows-1252 byte string.
    AsciiString = 3,
    /// UTF-16 string.
    UnicodeString = 4,
}

impl DictDataType {
    /// Returns the on-disk type byte (`DICT_NONE` truncates to `0xff`).
    #[must_use]
    pub const fn to_byte(self) -> u8 {
        self as u8
    }

    /// Decodes a serialized type byte, rejecting `DICT_NONE` and unknown values.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Bool),
            1 => Some(Self::Int),
            2 => Some(Self::Real),
            3 => Some(Self::AsciiString),
            4 => Some(Self::UnicodeString),
            _ => None,
        }
    }
}

/// One typed dictionary value.
#[derive(Debug, Clone, PartialEq)]
pub enum DictValue {
    /// Boolean value.
    Bool(bool),
    /// Signed 32-bit integer.
    Int(i32),
    /// Single-precision real.
    Real(f32),
    /// Windows-1252 byte string.
    AsciiString(AsciiString),
    /// UTF-16 string.
    UnicodeString(UnicodeString),
}

impl DictValue {
    /// Returns the value's [`DictDataType`].
    #[must_use]
    pub const fn data_type(&self) -> DictDataType {
        match self {
            Self::Bool(_) => DictDataType::Bool,
            Self::Int(_) => DictDataType::Int,
            Self::Real(_) => DictDataType::Real,
            Self::AsciiString(_) => DictDataType::AsciiString,
            Self::UnicodeString(_) => DictDataType::UnicodeString,
        }
    }
}

/// Errors produced by dictionary mutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DictError {
    /// The dictionary already holds [`DICT_MAX_LEN`] pairs.
    #[error("dictionary is full (maximum {DICT_MAX_LEN} pairs)")]
    Full,
    /// A mutation was attempted with [`NameKey::INVALID`].
    #[error("cannot store a value under an invalid name key")]
    InvalidKey,
}

/// Sorted, typed key/value property bag.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dict {
    pairs: BTreeMap<NameKey, DictValue>,
}

impl Dict {
    /// Creates an empty dictionary.
    ///
    /// The upstream constructor accepts a pre-allocation hint; `BTreeMap` has no equivalent and
    /// ignores it.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty dictionary with an allocation hint.
    #[must_use]
    pub fn with_capacity(_pairs: usize) -> Self {
        Self::default()
    }

    /// Removes every pair.
    pub fn clear(&mut self) {
        self.pairs.clear();
    }

    /// Returns the number of stored pairs.
    #[must_use]
    pub fn pair_count(&self) -> usize {
        self.pairs.len()
    }

    /// Returns whether the dictionary is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// Returns the value stored for `key`, if any.
    #[must_use]
    pub fn get(&self, key: NameKey) -> Option<&DictValue> {
        self.pairs.get(&key)
    }

    /// Returns the data type stored for `key`, or [`DictDataType::None`].
    #[must_use]
    pub fn get_type(&self, key: NameKey) -> DictDataType {
        self.pairs
            .get(&key)
            .map_or(DictDataType::None, DictValue::data_type)
    }

    /// Returns whether `key` holds a value of the requested type.
    #[must_use]
    pub fn known(&self, key: NameKey, data_type: DictDataType) -> bool {
        self.get_type(key) == data_type
    }

    /// Returns the key at sorted position `index`, or [`NameKey::INVALID`] when out of range.
    #[must_use]
    pub fn nth_key(&self, index: usize) -> NameKey {
        self.pairs
            .keys()
            .nth(index)
            .copied()
            .unwrap_or(NameKey::INVALID)
    }

    /// Returns the data type at sorted position `index`, or [`DictDataType::None`].
    #[must_use]
    pub fn nth_type(&self, index: usize) -> DictDataType {
        self.pairs
            .values()
            .nth(index)
            .map_or(DictDataType::None, DictValue::data_type)
    }

    /// Iterates pairs in ascending key order.
    pub fn iter(&self) -> impl Iterator<Item = (NameKey, &DictValue)> + '_ {
        self.pairs.iter().map(|(key, value)| (*key, value))
    }

    /// Returns the boolean stored for `key`, or `false` when missing or mistyped.
    #[must_use]
    pub fn get_bool(&self, key: NameKey) -> bool {
        self.try_get_bool(key).unwrap_or(false)
    }

    /// Returns the boolean stored for `key`, if present with the expected type.
    #[must_use]
    pub fn try_get_bool(&self, key: NameKey) -> Option<bool> {
        match self.pairs.get(&key) {
            Some(DictValue::Bool(value)) => Some(*value),
            _ => None,
        }
    }

    /// Returns the integer stored for `key`, or `0` when missing or mistyped.
    #[must_use]
    pub fn get_int(&self, key: NameKey) -> i32 {
        self.try_get_int(key).unwrap_or(0)
    }

    /// Returns the integer stored for `key`, if present with the expected type.
    #[must_use]
    pub fn try_get_int(&self, key: NameKey) -> Option<i32> {
        match self.pairs.get(&key) {
            Some(DictValue::Int(value)) => Some(*value),
            _ => None,
        }
    }

    /// Returns the real stored for `key`, or `0.0` when missing or mistyped.
    #[must_use]
    pub fn get_real(&self, key: NameKey) -> f32 {
        self.try_get_real(key).unwrap_or(0.0)
    }

    /// Returns the real stored for `key`, if present with the expected type.
    #[must_use]
    pub fn try_get_real(&self, key: NameKey) -> Option<f32> {
        match self.pairs.get(&key) {
            Some(DictValue::Real(value)) => Some(*value),
            _ => None,
        }
    }

    /// Returns the ASCII string stored for `key`, or an empty string when missing or mistyped.
    #[must_use]
    pub fn get_ascii_string(&self, key: NameKey) -> AsciiString {
        self.try_get_ascii_string(key).cloned().unwrap_or_default()
    }

    /// Returns the ASCII string stored for `key`, if present with the expected type.
    #[must_use]
    pub fn try_get_ascii_string(&self, key: NameKey) -> Option<&AsciiString> {
        match self.pairs.get(&key) {
            Some(DictValue::AsciiString(value)) => Some(value),
            _ => None,
        }
    }

    /// Returns the Unicode string stored for `key`, or an empty string when missing or mistyped.
    #[must_use]
    pub fn get_unicode_string(&self, key: NameKey) -> UnicodeString {
        self.try_get_unicode_string(key)
            .cloned()
            .unwrap_or_default()
    }

    /// Returns the Unicode string stored for `key`, if present with the expected type.
    #[must_use]
    pub fn try_get_unicode_string(&self, key: NameKey) -> Option<&UnicodeString> {
        match self.pairs.get(&key) {
            Some(DictValue::UnicodeString(value)) => Some(value),
            _ => None,
        }
    }

    /// Returns the boolean at sorted position `index`, or `false`.
    #[must_use]
    pub fn nth_bool(&self, index: usize) -> bool {
        match self.pairs.values().nth(index) {
            Some(DictValue::Bool(value)) => *value,
            _ => false,
        }
    }

    /// Returns the integer at sorted position `index`, or `0`.
    #[must_use]
    pub fn nth_int(&self, index: usize) -> i32 {
        match self.pairs.values().nth(index) {
            Some(DictValue::Int(value)) => *value,
            _ => 0,
        }
    }

    /// Returns the real at sorted position `index`, or `0.0`.
    #[must_use]
    pub fn nth_real(&self, index: usize) -> f32 {
        match self.pairs.values().nth(index) {
            Some(DictValue::Real(value)) => *value,
            _ => 0.0,
        }
    }

    /// Returns the ASCII string at sorted position `index`, or an empty string.
    #[must_use]
    pub fn nth_ascii_string(&self, index: usize) -> AsciiString {
        match self.pairs.values().nth(index) {
            Some(DictValue::AsciiString(value)) => value.clone(),
            _ => AsciiString::new(),
        }
    }

    /// Returns the Unicode string at sorted position `index`, or an empty string.
    #[must_use]
    pub fn nth_unicode_string(&self, index: usize) -> UnicodeString {
        match self.pairs.values().nth(index) {
            Some(DictValue::UnicodeString(value)) => value.clone(),
            _ => UnicodeString::new(),
        }
    }

    /// Stores a boolean, replacing any existing value of a different type.
    ///
    /// # Errors
    ///
    /// Returns [`DictError::InvalidKey`] for [`NameKey::INVALID`], or [`DictError::Full`] when a
    /// new key would exceed [`DICT_MAX_LEN`].
    pub fn set_bool(&mut self, key: NameKey, value: bool) -> Result<(), DictError> {
        self.set_value(key, DictValue::Bool(value))
    }

    /// Stores an integer, replacing any existing value of a different type.
    ///
    /// # Errors
    ///
    /// See [`Dict::set_bool`].
    pub fn set_int(&mut self, key: NameKey, value: i32) -> Result<(), DictError> {
        self.set_value(key, DictValue::Int(value))
    }

    /// Stores a real, replacing any existing value of a different type.
    ///
    /// # Errors
    ///
    /// See [`Dict::set_bool`].
    pub fn set_real(&mut self, key: NameKey, value: f32) -> Result<(), DictError> {
        self.set_value(key, DictValue::Real(value))
    }

    /// Stores an ASCII string, replacing any existing value of a different type.
    ///
    /// # Errors
    ///
    /// See [`Dict::set_bool`].
    pub fn set_ascii_string(&mut self, key: NameKey, value: AsciiString) -> Result<(), DictError> {
        self.set_value(key, DictValue::AsciiString(value))
    }

    /// Stores a Unicode string, replacing any existing value of a different type.
    ///
    /// # Errors
    ///
    /// See [`Dict::set_bool`].
    pub fn set_unicode_string(
        &mut self,
        key: NameKey,
        value: UnicodeString,
    ) -> Result<(), DictError> {
        self.set_value(key, DictValue::UnicodeString(value))
    }

    /// Stores an already-typed value.
    ///
    /// # Errors
    ///
    /// See [`Dict::set_bool`].
    pub fn set_value(&mut self, key: NameKey, value: DictValue) -> Result<(), DictError> {
        if !key.is_valid() {
            return Err(DictError::InvalidKey);
        }
        if !self.pairs.contains_key(&key) && self.pairs.len() >= DICT_MAX_LEN {
            return Err(DictError::Full);
        }
        self.pairs.insert(key, value);
        Ok(())
    }

    /// Removes the pair with `key`, returning whether one existed.
    pub fn remove(&mut self, key: NameKey) -> bool {
        self.pairs.remove(&key).is_some()
    }

    /// Copies `key` from `other`, replacing this dictionary's pair.
    ///
    /// When `other` does not contain the key, any local pair with that key is removed, matching
    /// `Dict::copyPairFrom`.
    ///
    /// # Errors
    ///
    /// Returns [`DictError::Full`] when a new key would exceed [`DICT_MAX_LEN`].
    pub fn copy_pair_from(&mut self, other: &Self, key: NameKey) -> Result<(), DictError> {
        if let Some(value) = other.pairs.get(&key) {
            self.set_value(key, value.clone())
        } else {
            self.pairs.remove(&key);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;
