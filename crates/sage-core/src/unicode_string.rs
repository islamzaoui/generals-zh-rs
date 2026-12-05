//! UTF-16 compatibility storage and operations for the game's Unicode string class.

use std::sync::Arc;

use encoding_rs::WINDOWS_1252;

use crate::strings::AsciiString;

/// UTF-16 string adapter corresponding to the original `UnicodeString`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct UnicodeString(Arc<Vec<u16>>);

impl UnicodeString {
    /// Maximum UTF-16 code-unit length used by the original string class.
    pub const MAX_LEN: usize = 32_767;

    /// Creates an empty UTF-16 string.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a string from UTF-16 units, stopping at the first NUL and maximum length.
    #[must_use]
    pub fn from_utf16(units: impl AsRef<[u16]>) -> Self {
        let input = units.as_ref();
        let end = input
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(input.len());
        Self(Arc::new(input[..end.min(Self::MAX_LEN)].to_vec()))
    }

    /// Creates a UTF-16 string from Rust text.
    #[must_use]
    pub fn from_text(value: &str) -> Self {
        let end = value.find('\0').unwrap_or(value.len());
        Self(Arc::new(
            value[..end].encode_utf16().take(Self::MAX_LEN).collect(),
        ))
    }

    /// Returns the stored UTF-16 code units.
    #[must_use]
    pub fn as_utf16(&self) -> &[u16] {
        self.0.as_slice()
    }

    /// Returns a lossy Rust string view.
    #[must_use]
    pub fn to_string_lossy(&self) -> String {
        String::from_utf16_lossy(self.as_utf16())
    }

    /// Returns the number of UTF-16 code units.
    #[must_use]
    pub fn get_length(&self) -> usize {
        self.0.len()
    }

    /// Returns whether the string is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns a UTF-16 code unit by index.
    #[must_use]
    pub fn get_char_at(&self, index: usize) -> Option<u16> {
        self.0.get(index).copied()
    }

    /// Returns the first UTF-16 code unit.
    #[must_use]
    pub fn front(&self) -> Option<u16> {
        self.0.first().copied()
    }

    /// Returns the final UTF-16 code unit.
    #[must_use]
    pub fn back(&self) -> Option<u16> {
        self.0.last().copied()
    }

    /// Clears the string.
    pub fn clear(&mut self) {
        self.0 = Arc::new(Vec::new());
    }

    /// Replaces the contents.
    pub fn set(&mut self, value: &str) {
        self.0 = Self::from_text(value).0;
    }

    /// Appends text without exceeding the UTF-16 code-unit limit.
    pub fn concat(&mut self, value: &str) {
        let remaining = Self::MAX_LEN.saturating_sub(self.0.len());
        if remaining == 0 {
            return;
        }
        let end = value.find('\0').unwrap_or(value.len());
        Arc::make_mut(&mut self.0).extend(value[..end].encode_utf16().take(remaining));
    }

    /// Removes leading and trailing Unicode whitespace.
    pub fn trim(&mut self) {
        let text = self.to_string_lossy();
        self.0 = Arc::new(text.trim().encode_utf16().collect());
    }

    /// Removes trailing Unicode whitespace.
    pub fn trim_end(&mut self) {
        let text = self.to_string_lossy();
        self.0 = Arc::new(text.trim_end().encode_utf16().collect());
    }

    /// Removes trailing occurrences of a UTF-16 code unit.
    pub fn trim_end_char(&mut self, character: u16) {
        let units = Arc::make_mut(&mut self.0);
        while units.last() == Some(&character) {
            units.pop();
        }
    }

    /// Applies Unicode lowercase conversion.
    pub fn to_lower(&mut self) {
        self.0 = Arc::new(
            self.to_string_lossy()
                .to_lowercase()
                .encode_utf16()
                .collect(),
        );
    }

    /// Applies Unicode uppercase conversion.
    pub fn to_upper(&mut self) {
        self.0 = Arc::new(
            self.to_string_lossy()
                .to_uppercase()
                .encode_utf16()
                .collect(),
        );
    }

    /// Removes one UTF-16 code unit.
    pub fn remove_last_char(&mut self) {
        Arc::make_mut(&mut self.0).pop();
    }

    /// Removes up to count UTF-16 code units from the end.
    pub fn truncate_by(&mut self, count: usize) {
        let length = self.0.len().saturating_sub(count);
        Arc::make_mut(&mut self.0).truncate(length);
    }

    /// Truncates to at most `max_length` UTF-16 code units.
    pub fn truncate_to(&mut self, max_length: usize) {
        Arc::make_mut(&mut self.0).truncate(max_length.min(Self::MAX_LEN));
    }

    /// Case-sensitive UTF-16 code-unit comparison.
    #[must_use]
    pub fn compare(&self, other: &Self) -> std::cmp::Ordering {
        self.as_utf16().cmp(other.as_utf16())
    }

    /// Unicode lowercase comparison.
    #[must_use]
    pub fn compare_no_case(&self, other: &Self) -> std::cmp::Ordering {
        self.to_string_lossy()
            .to_lowercase()
            .cmp(&other.to_string_lossy().to_lowercase())
    }

    /// Tests whether this string begins with a prefix.
    #[must_use]
    pub fn starts_with(&self, prefix: &str) -> bool {
        self.to_string_lossy().starts_with(prefix)
    }

    /// Tests whether this string ends with a suffix.
    #[must_use]
    pub fn ends_with(&self, suffix: &str) -> bool {
        self.to_string_lossy().ends_with(suffix)
    }

    /// Extracts the next token and removes it plus following separators.
    pub fn next_token(&mut self, separators: Option<&[u16]>) -> Option<Self> {
        let default_separators: Vec<u16> = " \t\r\n".encode_utf16().collect();
        let separators = separators.unwrap_or(&default_separators);
        let units = self.as_utf16();
        let Some(start) = units.iter().position(|unit| !separators.contains(unit)) else {
            self.clear();
            return None;
        };
        let end = units[start..]
            .iter()
            .position(|unit| separators.contains(unit))
            .map_or(units.len(), |offset| start + offset);
        let token = Self::from_utf16(&units[start..end]);
        let rest = units[end..]
            .iter()
            .position(|unit| !separators.contains(unit))
            .map_or(units.len(), |offset| end + offset);
        self.0 = Arc::new(units[rest..].to_vec());
        Some(token)
    }

    /// Replaces this string with a Windows-1252 decoding of the supplied bytes.
    pub fn translate_from_ascii(&mut self, source: &AsciiString) {
        self.0 = Arc::new(
            WINDOWS_1252
                .decode(source.as_bytes())
                .0
                .encode_utf16()
                .take(Self::MAX_LEN)
                .collect(),
        );
    }
}

impl From<&str> for UnicodeString {
    fn from(value: &str) -> Self {
        Self::from_text(value)
    }
}
impl std::fmt::Display for UnicodeString {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.to_string_lossy())
    }
}

impl std::str::FromStr for UnicodeString {
    type Err = std::convert::Infallible;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(UnicodeString::from_text(value))
    }
}
