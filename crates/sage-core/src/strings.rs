//! Copy-on-write adapters for the game's byte and UTF-16 string classes.
//!
//! Ported from: Core/GameEngine/Include/Common/AsciiString.h and UnicodeString.h.
//! The original Windows build uses the active ANSI code page. This portable port
//! fixes that boundary to Windows-1252 so conversions are reproducible on every OS.

use std::borrow::Cow;
use std::sync::Arc;

use encoding_rs::WINDOWS_1252;

/// Byte-oriented string adapter corresponding to Generals' `AsciiString`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct AsciiString(Arc<Vec<u8>>);

impl AsciiString {
    /// Maximum byte length accepted by the original class.
    pub const MAX_LEN: usize = 32_767;
    /// Creates an empty string.
    #[must_use]
    pub fn new() -> Self { Self::default() }
    /// Creates a string from bytes, stopping at the first C NUL byte.
    #[must_use]
    pub fn from_bytes(bytes: impl AsRef<[u8]>) -> Self {
        let input = bytes.as_ref();
        let end = input.iter().position(|byte| *byte == 0).unwrap_or(input.len());
        Self(Arc::new(input[..end.min(Self::MAX_LEN)].to_vec()))
    }
    /// Returns the underlying bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] { self.0.as_slice() }
    /// Returns a lossy UTF-8 view without changing the stored bytes.
    #[must_use]
    pub fn to_string_lossy(&self) -> Cow<'_, str> { String::from_utf8_lossy(self.as_bytes()) }
    /// Returns the number of bytes/characters.
    #[must_use]
    pub fn get_length(&self) -> usize { self.0.len() }
    /// Returns the number of bytes.
    #[must_use]
    pub fn get_byte_count(&self) -> usize { self.0.len() }
    /// Returns whether the string is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    /// Clears the string.
    pub fn clear(&mut self) { self.0 = Arc::new(Vec::new()); }
    /// Replaces the contents.
    pub fn set(&mut self, value: &str) { self.0 = Arc::new(value.as_bytes()[..value.as_bytes().iter().position(|b| *b == 0).unwrap_or(value.len()).min(Self::MAX_LEN)].to_vec()); }
    /// Appends bytes from a string, respecting the class length limit.
    pub fn concat(&mut self, value: &str) {
        let remaining = Self::MAX_LEN.saturating_sub(self.0.len());
        if remaining == 0 { return; }
        let bytes = value.as_bytes();
        let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len()).min(remaining);
        Arc::make_mut(&mut self.0).extend_from_slice(&bytes[..end]);
    }
    /// Removes leading and trailing ASCII whitespace.
    pub fn trim(&mut self) {
        let bytes = self.as_bytes();
        let start = bytes.iter().position(|byte| !byte.is_ascii_whitespace()).unwrap_or(bytes.len());
        let end = bytes.iter().rposition(|byte| !byte.is_ascii_whitespace()).map_or(start, |i| i + 1);
        self.0 = Arc::new(bytes[start..end].to_vec());
    }
    /// Removes trailing ASCII whitespace.
    pub fn trim_end(&mut self) {
        let end = self.as_bytes().iter().rposition(|byte| !byte.is_ascii_whitespace()).map_or(0, |i| i + 1);
        Arc::make_mut(&mut self.0).truncate(end);
    }
    /// Removes trailing copies of a byte.
    pub fn trim_end_char(&mut self, character: u8) {
        let bytes = Arc::make_mut(&mut self.0);
        while bytes.last() == Some(&character) { bytes.pop(); }
    }
    /// Converts ASCII letters to lowercase in place.
    pub fn to_lower(&mut self) { for byte in Arc::make_mut(&mut self.0) { byte.make_ascii_lowercase(); } }
    /// Converts ASCII letters to uppercase in place.
    pub fn to_upper(&mut self) { for byte in Arc::make_mut(&mut self.0) { byte.make_ascii_uppercase(); } }
    /// Removes the final byte.
    pub fn remove_last_char(&mut self) { Arc::make_mut(&mut self.0).pop(); }
    /// Removes up to `count` bytes from the end.
    pub fn truncate_by(&mut self, count: usize) { let length = self.0.len().saturating_sub(count); Arc::make_mut(&mut self.0).truncate(length); }
    /// Truncates to at most `max_length` bytes.
    pub fn truncate_to(&mut self, max_length: usize) { Arc::make_mut(&mut self.0).truncate(max_length.min(Self::MAX_LEN)); }
    /// Case-sensitive byte comparison.
    #[must_use]
    pub fn compare(&self, other: &Self) -> std::cmp::Ordering { self.as_bytes().cmp(other.as_bytes()) }
    /// ASCII case-insensitive comparison.
    #[must_use]
    pub fn compare_no_case(&self, other: &Self) -> std::cmp::Ordering {
        self.as_bytes().iter().map(u8::to_ascii_lowercase).cmp(other.as_bytes().iter().map(u8::to_ascii_lowercase))
    }
    /// Tests whether this string begins with a prefix.
    #[must_use]
    pub fn starts_with(&self, prefix: &str) -> bool { self.as_bytes().starts_with(prefix.as_bytes()) }
    /// Tests whether this string begins with a prefix without ASCII case sensitivity.
    #[must_use]
    pub fn starts_with_no_case(&self, prefix: &str) -> bool { self.as_bytes().get(..prefix.len()).is_some_and(|v| v.eq_ignore_ascii_case(prefix.as_bytes())) }
    /// Tests whether this string ends with a suffix.
    #[must_use]
    pub fn ends_with(&self, suffix: &str) -> bool { self.as_bytes().ends_with(suffix.as_bytes()) }
    /// Tests whether this string equals `NONE` ignoring ASCII case.
    #[must_use]
    pub fn is_none(&self) -> bool { self.as_bytes().eq_ignore_ascii_case(b"NONE") }
    /// Extracts the next non-empty token and removes it plus following separators.
    pub fn next_token(&mut self, separators: Option<&[u8]>) -> Option<Self> {
        let separators = separators.unwrap_or(b" \t\r\n");
        let bytes = self.as_bytes();
        let start = bytes.iter().position(|byte| !separators.contains(byte))?;
        let end = bytes[start..].iter().position(|byte| separators.contains(byte)).map_or(bytes.len(), |offset| start + offset);
        let token = Self::from_bytes(&bytes[start..end]);
        let rest = bytes[end..].iter().position(|byte| !separators.contains(byte)).map_or(bytes.len(), |offset| end + offset);
        self.0 = Arc::new(bytes[rest..].to_vec());
        Some(token)
    }
    /// Converts Unicode text to the portable Windows-1252 byte representation.
    pub fn translate_from_unicode(&mut self, source: &UnicodeString) {
        let text = String::from_utf16_lossy(source.as_utf16());
        let (encoded, _, _) = WINDOWS_1252.encode(&text);
        self.0 = Arc::new(encoded.iter().copied().take(Self::MAX_LEN).collect());
    }
}

impl From<&str> for AsciiString { fn from(value: &str) -> Self { Self::from_bytes(value.as_bytes()) } }
impl From<String> for AsciiString { fn from(value: String) -> Self { Self::from(value.as_str()) } }
impl std::fmt::Display for AsciiString { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.to_string_lossy()) } }

/// UTF-16 string adapter corresponding to Generals' `UnicodeString`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct UnicodeString(Arc<Vec<u16>>);

impl UnicodeString {
    /// Creates an empty UTF-16 string.
    #[must_use]
    pub fn new() -> Self { Self::default() }
    /// Creates a string from UTF-16 units, stopping at the first NUL unit.
    #[must_use]
    pub fn from_utf16(units: impl AsRef<[u16]>) -> Self {
        let input = units.as_ref();
        let end = input.iter().position(|unit| *unit == 0).unwrap_or(input.len());
        Self(Arc::new(input[..end].to_vec()))
    }
    /// Creates a UTF-16 string from Rust text.
    #[must_use]
    pub fn from_str(value: &str) -> Self { Self(Arc::new(value.encode_utf16().collect())) }
    /// Returns the stored UTF-16 code units.
    #[must_use]
    pub fn as_utf16(&self) -> &[u16] { self.0.as_slice() }
    /// Returns a lossy Rust string view.
    #[must_use]
    pub fn to_string_lossy(&self) -> String { String::from_utf16_lossy(self.as_utf16()) }
    /// Returns the number of UTF-16 code units.
    #[must_use]
    pub fn get_length(&self) -> usize { self.0.len() }
    /// Returns whether the string is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
    /// Clears the string.
    pub fn clear(&mut self) { self.0 = Arc::new(Vec::new()); }
    /// Replaces the string contents.
    pub fn set(&mut self, value: &str) { self.0 = Self::from_str(value).0; }
    /// Appends Rust text.
    pub fn concat(&mut self, value: &str) { Arc::make_mut(&mut self.0).extend(value.encode_utf16()); }
    /// Trims Unicode whitespace at both ends.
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
        while units.last() == Some(&character) { units.pop(); }
    }
    /// Applies Unicode lowercase conversion.
    pub fn to_lower(&mut self) { self.0 = Arc::new(self.to_string_lossy().to_lowercase().encode_utf16().collect()); }
    /// Applies Unicode uppercase conversion.
    pub fn to_upper(&mut self) { self.0 = Arc::new(self.to_string_lossy().to_uppercase().encode_utf16().collect()); }
    /// Removes one UTF-16 code unit.
    pub fn remove_last_char(&mut self) { Arc::make_mut(&mut self.0).pop(); }
    /// Removes up to `count` UTF-16 code units from the end.
    pub fn truncate_by(&mut self, count: usize) { let len = self.0.len().saturating_sub(count); Arc::make_mut(&mut self.0).truncate(len); }
    /// Truncates to at most `max_length` UTF-16 code units.
    pub fn truncate_to(&mut self, max_length: usize) { Arc::make_mut(&mut self.0).truncate(max_length); }
    /// Case-sensitive UTF-16 code-unit comparison.
    #[must_use]
    pub fn compare(&self, other: &Self) -> std::cmp::Ordering { self.as_utf16().cmp(other.as_utf16()) }
    /// Unicode lowercase comparison.
    #[must_use]
    pub fn compare_no_case(&self, other: &Self) -> std::cmp::Ordering { self.to_string_lossy().to_lowercase().cmp(&other.to_string_lossy().to_lowercase()) }
    /// Tests whether this string begins with a prefix.
    #[must_use]
    pub fn starts_with(&self, prefix: &str) -> bool { self.to_string_lossy().starts_with(prefix) }
    /// Tests whether this string ends with a suffix.
    #[must_use]
    pub fn ends_with(&self, suffix: &str) -> bool { self.to_string_lossy().ends_with(suffix) }
    /// Extracts a token and removes it plus following separators.
    pub fn next_token(&mut self, separators: Option<&[u16]>) -> Option<Self> {
        let separators = separators.map_or_else(|| " \t\r\n".encode_utf16().collect::<Vec<_>>(), <[u16]>::to_vec);
        let units = self.as_utf16();
        let start = units.iter().position(|unit| !separators.contains(unit))?;
        let end = units[start..].iter().position(|unit| separators.contains(unit)).map_or(units.len(), |offset| start + offset);
        let token = Self::from_utf16(&units[start..end]);
        let rest = units[end..].iter().position(|unit| !separators.contains(unit)).map_or(units.len(), |offset| end + offset);
        self.0 = Arc::new(units[rest..].to_vec());
        Some(token)
    }
    /// Converts the stored UTF-16 text to Windows-1252.
    pub fn translate_from_ascii(&mut self, source: &AsciiString) {
        let (decoded, _, _) = WINDOWS_1252.decode(source.as_bytes());
        self.0 = Arc::new(decoded.encode_utf16().collect());
    }
}
impl From<&str> for UnicodeString { fn from(value: &str) -> Self { Self::from_str(value) } }
impl std::fmt::Display for UnicodeString { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.to_string_lossy()) } }

#[cfg(test)]
mod tests {
    use super::{AsciiString, UnicodeString};

    #[test]
    fn ascii_string_clones_are_copy_on_write_and_trim_tokens() {
        let mut source = AsciiString::from("  Alpha,Beta  ");
        let clone = source.clone();
        source.trim();
        let token = source.next_token(Some(b",")).unwrap();
        assert_eq!(token.to_string(), "Alpha");
        assert_eq!(source.to_string(), "Beta");
        assert_eq!(clone.to_string(), "  Alpha,Beta  ");
    }

    #[test]
    fn unicode_string_uses_utf16_units_and_windows_1252_translation() {
        let original = UnicodeString::from("Café 東京");
        let mut ascii = AsciiString::new();
        ascii.translate_from_unicode(&original);
        assert_eq!(ascii.as_bytes(), b"Caf\xe9 ??");
        let mut round_trip = UnicodeString::new();
        round_trip.translate_from_ascii(&ascii);
        assert_eq!(round_trip.to_string(), "Café ??");
        assert_eq!(UnicodeString::from("😀").get_length(), 2);
    }
}
