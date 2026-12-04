//! Copy-on-write adapters for the game's byte and UTF-16 string classes.
//!
//! Ported from: Core/GameEngine/Include/Common/AsciiString.h and UnicodeString.h.
//! Raw `AsciiString` storage is Windows-1252, selected explicitly so behavior is
//! stable across host operating systems rather than inheriting each OS locale.

use std::borrow::Cow;
use std::sync::Arc;

use encoding_rs::WINDOWS_1252;

fn encode_ansi(value: &str, limit: usize) -> Vec<u8> {
    let end = value.find('\0').unwrap_or(value.len());
    let mut output = Vec::with_capacity(limit.min(end));
    for character in value[..end].chars() {
        if output.len() == limit {
            break;
        }
        let mut utf8 = [0_u8; 4];
        let scalar = character.encode_utf8(&mut utf8);
        let (encoded, _, had_errors) = WINDOWS_1252.encode(scalar);
        if had_errors {
            output.push(b'?');
        } else {
            output.extend_from_slice(&encoded);
        }
    }
    output
}

/// Byte-oriented string adapter corresponding to the original `AsciiString`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct AsciiString(Arc<Vec<u8>>);

impl AsciiString {
    /// Maximum byte length accepted by the original class.
    pub const MAX_LEN: usize = 32_767;

    /// Creates an empty string.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a string from raw Windows-1252 bytes, stopping at the first NUL.
    #[must_use]
    pub fn from_bytes(bytes: impl AsRef<[u8]>) -> Self {
        let input = bytes.as_ref();
        let end = input
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(input.len());
        Self(Arc::new(input[..end.min(Self::MAX_LEN)].to_vec()))
    }

    /// Returns the stored Windows-1252 bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_slice()
    }

    /// Decodes the stored bytes using Windows-1252.
    #[must_use]
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        WINDOWS_1252.decode(self.as_bytes()).0
    }

    /// Returns the number of bytes/characters.
    #[must_use]
    pub fn get_length(&self) -> usize {
        self.0.len()
    }

    /// Returns the number of stored bytes.
    #[must_use]
    pub fn get_byte_count(&self) -> usize {
        self.0.len()
    }

    /// Returns whether the string is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns a character byte by index.
    #[must_use]
    pub fn get_char_at(&self, index: usize) -> Option<u8> {
        self.0.get(index).copied()
    }

    /// Returns the first byte.
    #[must_use]
    pub fn front(&self) -> Option<u8> {
        self.0.first().copied()
    }

    /// Returns the final byte.
    #[must_use]
    pub fn back(&self) -> Option<u8> {
        self.0.last().copied()
    }

    /// Clears the string.
    pub fn clear(&mut self) {
        self.0 = Arc::new(Vec::new());
    }

    /// Replaces the contents from Unicode text using Windows-1252.
    pub fn set(&mut self, value: &str) {
        self.0 = Arc::new(encode_ansi(value, Self::MAX_LEN));
    }

    /// Appends text using Windows-1252, respecting the original length limit.
    pub fn concat(&mut self, value: &str) {
        let remaining = Self::MAX_LEN.saturating_sub(self.0.len());
        if remaining == 0 {
            return;
        }
        Arc::make_mut(&mut self.0).extend(encode_ansi(value, remaining));
    }

    /// Removes leading and trailing ASCII whitespace.
    pub fn trim(&mut self) {
        let bytes = self.as_bytes();
        let start = bytes
            .iter()
            .position(|byte| !byte.is_ascii_whitespace())
            .unwrap_or(bytes.len());
        let end = bytes
            .iter()
            .rposition(|byte| !byte.is_ascii_whitespace())
            .map_or(start, |index| index + 1);
        self.0 = Arc::new(bytes[start..end].to_vec());
    }

    /// Removes trailing ASCII whitespace.
    pub fn trim_end(&mut self) {
        let end = self
            .as_bytes()
            .iter()
            .rposition(|byte| !byte.is_ascii_whitespace())
            .map_or(0, |index| index + 1);
        Arc::make_mut(&mut self.0).truncate(end);
    }

    /// Removes trailing copies of a byte.
    pub fn trim_end_char(&mut self, character: u8) {
        let bytes = Arc::make_mut(&mut self.0);
        while bytes.last() == Some(&character) {
            bytes.pop();
        }
    }

    /// Converts ASCII letters to lowercase in place.
    pub fn to_lower(&mut self) {
        for byte in Arc::make_mut(&mut self.0) {
            byte.make_ascii_lowercase();
        }
    }

    /// Converts ASCII letters to uppercase in place.
    pub fn to_upper(&mut self) {
        for byte in Arc::make_mut(&mut self.0) {
            byte.make_ascii_uppercase();
        }
    }

    /// Removes the final byte.
    pub fn remove_last_char(&mut self) {
        Arc::make_mut(&mut self.0).pop();
    }

    /// Removes up to count bytes from the end.
    pub fn truncate_by(&mut self, count: usize) {
        let length = self.0.len().saturating_sub(count);
        Arc::make_mut(&mut self.0).truncate(length);
    }

    /// Truncates to at most `max_length` bytes.
    pub fn truncate_to(&mut self, max_length: usize) {
        Arc::make_mut(&mut self.0).truncate(max_length.min(Self::MAX_LEN));
    }

    /// Case-sensitive byte comparison.
    #[must_use]
    pub fn compare(&self, other: &Self) -> std::cmp::Ordering {
        self.as_bytes().cmp(other.as_bytes())
    }

    /// ASCII case-insensitive byte comparison.
    #[must_use]
    pub fn compare_no_case(&self, other: &Self) -> std::cmp::Ordering {
        self.as_bytes()
            .iter()
            .map(u8::to_ascii_lowercase)
            .cmp(other.as_bytes().iter().map(u8::to_ascii_lowercase))
    }

    /// Tests whether the string begins with a Unicode prefix encoded as Windows-1252.
    #[must_use]
    pub fn starts_with(&self, prefix: &str) -> bool {
        self.as_bytes()
            .starts_with(&encode_ansi(prefix, Self::MAX_LEN))
    }

    /// Tests whether the string begins with a prefix without ASCII case sensitivity.
    #[must_use]
    pub fn starts_with_no_case(&self, prefix: &str) -> bool {
        let encoded = encode_ansi(prefix, Self::MAX_LEN);
        self.as_bytes()
            .get(..encoded.len())
            .is_some_and(|value| value.eq_ignore_ascii_case(&encoded))
    }

    /// Tests whether the string ends with a Unicode suffix encoded as Windows-1252.
    #[must_use]
    pub fn ends_with(&self, suffix: &str) -> bool {
        self.as_bytes()
            .ends_with(&encode_ansi(suffix, Self::MAX_LEN))
    }

    /// Tests whether the string equals NONE ignoring ASCII case.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.as_bytes().eq_ignore_ascii_case(b"NONE")
    }

    /// Extracts the next non-empty token and removes it plus following separators.
    pub fn next_token(&mut self, separators: Option<&[u8]>) -> Option<Self> {
        let separators = separators.unwrap_or(b" \t\r\n");
        let bytes = self.as_bytes();
        let Some(start) = bytes.iter().position(|byte| !separators.contains(byte)) else {
            self.clear();
            return None;
        };
        let end = bytes[start..]
            .iter()
            .position(|byte| separators.contains(byte))
            .map_or(bytes.len(), |offset| start + offset);
        let token = Self::from_bytes(&bytes[start..end]);
        let rest = bytes[end..]
            .iter()
            .position(|byte| !separators.contains(byte))
            .map_or(bytes.len(), |offset| end + offset);
        self.0 = Arc::new(bytes[rest..].to_vec());
        Some(token)
    }

    /// Replaces this string with Unicode text converted to Windows-1252.
    pub fn translate_from_unicode(&mut self, source: &UnicodeString) {
        self.0 = Arc::new(encode_ansi(&source.to_string_lossy(), Self::MAX_LEN));
    }
}

impl From<&str> for AsciiString {
    fn from(value: &str) -> Self {
        Self(Arc::new(encode_ansi(value, Self::MAX_LEN)))
    }
}
impl From<String> for AsciiString {
    fn from(value: String) -> Self {
        Self::from(value.as_str())
    }
}
impl std::fmt::Display for AsciiString {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.to_string_lossy())
    }
}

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
    pub fn from_str(value: &str) -> Self {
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
        self.0 = Self::from_str(value).0;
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
        Self::from_str(value)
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
        Ok(UnicodeString::from_str(value))
    }
}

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
    fn ansi_bytes_use_windows_1252_and_round_trip_through_utf16() {
        let unicode = UnicodeString::from("Café 東京");
        let mut ascii = AsciiString::new();
        ascii.translate_from_unicode(&unicode);
        assert_eq!(ascii.as_bytes(), b"Caf\xe9 ??");
        assert_eq!(ascii.to_string(), "Café ??");
        let mut round_trip = UnicodeString::new();
        round_trip.translate_from_ascii(&ascii);
        assert_eq!(round_trip.to_string(), "Café ??");
        assert_eq!(UnicodeString::from("😀").get_length(), 2);
        assert_eq!(AsciiString::from("😀").as_bytes(), b"?");
    }

    #[test]
    fn c_string_terminators_and_length_limits_are_respected() {
        assert_eq!(AsciiString::from("A\0B").to_string(), "A");
        assert_eq!(UnicodeString::from("A\0B").to_string(), "A");
        assert_eq!(UnicodeString::from_utf16([65, 0, 66]).get_length(), 1);
    }
}
