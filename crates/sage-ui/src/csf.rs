//! Compiled `.csf` string table reader.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GameText.cpp` (`CSF_ID`, `CSF_LABEL`,
//! `CSF_STRING`, `CSF_STRINGWITHWAVE`, `CSFHeader`, `getCSFInfo`, `parseCSF`, `stripSpaces`).
//!
//! The file starts with a six-word header (id, version, label count, string count, reserved,
//! language id) in little-endian order, followed by one `LBL ` record per label. Each label record
//! carries a string count, the ASCII label, and that many `STR `/`STRW` records. Text is stored as
//! bitwise-complemented UTF-16 code units; `STRW` records add a wave name the speech system plays.
//! Upstream keeps only the first string of a label and the first non-empty wave name, then
//! collapses whitespace with `stripSpaces`, which this module reproduces.

/// `'CSF '`, the header signature.
pub const CSF_ID: u32 = 0x4353_4620;
/// `'LBL '`, a label record.
pub const CSF_LABEL: u32 = 0x4C42_4C20;
/// `'STR '`, a text record.
pub const CSF_STRING: u32 = 0x5354_5220;
/// `'STRW'`, a text record followed by a wave name.
pub const CSF_STRINGWITHWAVE: u32 = 0x5354_5257;
/// The version upstream writes (`CSF_VERSION`).
pub const CSF_VERSION: u32 = 3;
/// `LANGUAGE_ID_US`, used when a version-1 table carries no language word.
pub const LANGUAGE_ID_US: u32 = 0;
/// Size of the on-disk header in bytes.
pub const CSF_HEADER_SIZE: usize = 24;

/// One localized string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsfEntry {
    /// Label used by `fetch`.
    pub label: String,
    /// Text of the label's first string record.
    pub text: String,
    /// Wave name of the label's first `STRW` record, empty when there is none.
    pub speech: String,
}

/// A parsed string table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsfTable {
    /// File format version from the header.
    pub version: u32,
    /// Language id from the header (or [`LANGUAGE_ID_US`] for version 1).
    pub language: u32,
    /// Label count declared by the header.
    pub declared_labels: u32,
    /// String count declared by the header.
    pub declared_strings: u32,
    /// Parsed labels in file order.
    pub entries: Vec<CsfEntry>,
}

/// Why a `.csf` table could not be read.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CsfError {
    /// The file is shorter than the header.
    #[error("string table is {actual} bytes, shorter than the {expected}-byte header")]
    TruncatedHeader {
        /// Bytes required.
        expected: usize,
        /// Bytes present.
        actual: usize,
    },
    /// The signature is not `'CSF '`.
    #[error("bad string table signature 0x{found:08X}")]
    BadSignature {
        /// Signature that was read.
        found: u32,
    },
    /// A record ended before its declared payload.
    #[error("record at offset {offset} needs {length} bytes but only {available} remain")]
    Overrun {
        /// Offset of the record payload.
        offset: usize,
        /// Bytes the record declares.
        length: usize,
        /// Bytes left in the file.
        available: usize,
    },
    /// A label position held something other than `'LBL '`.
    #[error("expected a label record at offset {offset}, found 0x{found:08X}")]
    BadLabelRecord {
        /// Record signature that was read.
        found: u32,
        /// Offset of the signature.
        offset: usize,
    },
    /// A string position held something other than `'STR '`/`'STRW'`.
    #[error("expected a string record at offset {offset}, found 0x{found:08X}")]
    BadStringRecord {
        /// Record signature that was read.
        found: u32,
        /// Offset of the signature.
        offset: usize,
    },
    /// A label is not ASCII.
    #[error("label at offset {offset} is not ASCII")]
    InvalidLabel {
        /// Offset of the label bytes.
        offset: usize,
    },
    /// A text record is not valid UTF-16.
    #[error("label {label:?} carries an invalid UTF-16 string")]
    InvalidText {
        /// Label whose text failed to decode.
        label: String,
    },
}

impl CsfTable {
    /// Looks a label up case-insensitively, the way the sorted lookup table does.
    #[must_use]
    pub fn get(&self, label: &str) -> Option<&CsfEntry> {
        self.entries
            .iter()
            .find(|entry| entry.label.eq_ignore_ascii_case(label))
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn u32(&mut self) -> Result<u32, CsfError> {
        let chunk = self.take(4)?;
        Ok(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], CsfError> {
        let available = self.bytes.len().saturating_sub(self.offset);
        if length > available {
            return Err(CsfError::Overrun {
                offset: self.offset,
                length,
                available,
            });
        }
        let start = self.offset;
        self.offset += length;
        Ok(&self.bytes[start..self.offset])
    }

    fn ascii(&mut self, length: usize) -> Result<String, CsfError> {
        let offset = self.offset;
        let bytes = self.take(length)?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| CsfError::InvalidLabel { offset })
    }

    fn wide_text(&mut self, length: usize, label: &str) -> Result<String, CsfError> {
        let bytes = self.take(length.saturating_mul(2))?;
        let units: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|pair| !u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        String::from_utf16(&units).map_err(|_| CsfError::InvalidText {
            label: label.to_owned(),
        })
    }
}

/// Parses a compiled `.csf` string table.
///
/// # Errors
///
/// Returns [`CsfError`] when the header signature is wrong, a record is truncated, a record id is
/// not the expected one, or the label count in the header is not met.
pub fn parse_csf(bytes: &[u8]) -> Result<CsfTable, CsfError> {
    if bytes.len() < CSF_HEADER_SIZE {
        return Err(CsfError::TruncatedHeader {
            expected: CSF_HEADER_SIZE,
            actual: bytes.len(),
        });
    }
    let mut reader = Reader::new(bytes);
    let id = reader.u32()?;
    if id != CSF_ID {
        return Err(CsfError::BadSignature { found: id });
    }
    let version = reader.u32()?;
    let declared_labels = reader.u32()?;
    let declared_strings = reader.u32()?;
    let _skip = reader.u32()?;
    let language = if version >= 2 {
        reader.u32()?
    } else {
        LANGUAGE_ID_US
    };

    let mut entries = Vec::new();
    for _ in 0..declared_labels {
        let record_offset = reader.offset;
        let id = reader.u32()?;
        if id != CSF_LABEL {
            return Err(CsfError::BadLabelRecord {
                found: id,
                offset: record_offset,
            });
        }
        let string_count = reader.u32()?;
        let label_length = usize::try_from(reader.u32()?).unwrap_or(usize::MAX);
        let label = reader.ascii(label_length)?;
        let mut text = String::new();
        let mut speech = String::new();
        for index in 0..string_count {
            let record_offset = reader.offset;
            let id = reader.u32()?;
            if id != CSF_STRING && id != CSF_STRINGWITHWAVE {
                return Err(CsfError::BadStringRecord {
                    found: id,
                    offset: record_offset,
                });
            }
            let length = usize::try_from(reader.u32()?).unwrap_or(usize::MAX);
            let decoded = reader.wide_text(length, &label)?;
            if index == 0 {
                text = strip_spaces(&decoded);
            }
            if id == CSF_STRINGWITHWAVE {
                let wave_length = usize::try_from(reader.u32()?).unwrap_or(usize::MAX);
                let wave = reader.ascii(wave_length)?;
                if index == 0 && speech.is_empty() {
                    speech = wave;
                }
            }
        }
        entries.push(CsfEntry {
            label,
            text,
            speech,
        });
    }
    Ok(CsfTable {
        version,
        language,
        declared_labels,
        declared_strings,
        entries,
    })
}

/// `GameTextManager::stripSpaces`: collapse runs of spaces, drop a space before a line break or
/// tab, and trim both ends.
#[must_use]
pub fn strip_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut previous = '\0';
    let mut skipping = true;
    for ch in text.chars() {
        if ch == ' ' && (previous == ' ' || skipping) {
            continue;
        }
        if ch == '\n' || ch == '\t' {
            if previous == ' ' {
                out.pop();
            }
            skipping = true;
            out.push(ch);
            previous = ch;
            continue;
        }
        out.push(ch);
        previous = ch;
        skipping = false;
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}
