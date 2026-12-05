//! `GameTextManager`: label lookup over the global and map string tables.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GameText.cpp` (`GameTextManager::init`,
//! `reset`, `fetch`, `fetchFormat`, `fetchOrSubstitute`, `fetchOrSubstituteFormatVA`,
//! `getStringsWithLabelPrefix`, `initMapStringFile`) and the `GameTextInterface` contract in
//! `Core/GameEngine/Include/GameClient/GameText.h`.
//!
//! The manager keeps the global table (`data/<language>/Generals.csf` or `data/Generals.str`) and
//! the per-map table (`initMapStringFile`), resolves labels case-insensitively as the upstream
//! sorted lookup does, remembers labels that were missing so a session logs each once, and formats
//! localized text with the printf-style arguments the UI passes.

use std::collections::BTreeMap;

use sage_vfs::VirtualFileSystem;

use crate::csf::{CSF_VERSION, CsfEntry, CsfError, LANGUAGE_ID_US, parse_csf};
use crate::strfile::{StrFileError, StringEntry, parse_string_table};
use crate::{UiError, csf};

/// Text shown when the string manager never found a table.
pub const FAILED_TEXT: &str = "***FATAL*** String Manager failed to initialize properly";

/// Candidate locations of the global text table, most specific first.
///
/// Upstream reads the text table first and falls back to the compiled one
/// (`g_strFile = "data\\Generals.str"`, `g_csfFile = "data\\%s\\Generals.csf"`).
pub const GLOBAL_STRING_FILE: &str = "Data/Generals.str";
/// Compiled table pattern with the language directory filled in.
pub const GLOBAL_CSF_FILE: &str = "Data/{language}/Generals.csf";

/// Which kind of table was loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringTableKind {
    /// Text `.str` table.
    Text,
    /// Compiled `.csf` table.
    Compiled,
}

/// Description of the table `GameText::load_from_vfs` picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedTable {
    /// Virtual path the table was read from.
    pub source: String,
    /// Number of labels it contributed.
    pub entries: usize,
    /// Which format the table used.
    pub kind: StringTableKind,
}

#[derive(Debug, Clone)]
struct Entry {
    label: String,
    text: String,
    speech: String,
}

/// One printf-style argument for [`GameText::fetch_format`].
#[derive(Debug, Clone, PartialEq)]
pub enum FormatArg {
    /// Signed integer (`%d`, `%i`, `%u`, `%x`).
    Int(i64),
    /// Floating point (`%f`).
    Float(f64),
    /// Text (`%s`).
    Text(String),
    /// Single character (`%c`).
    Char(char),
}

/// The port's `GameTextManager`.
#[derive(Debug, Clone)]
pub struct GameText {
    language: u32,
    global: BTreeMap<String, Entry>,
    map: BTreeMap<String, Entry>,
    missing: Vec<String>,
    failed: String,
}

impl Default for GameText {
    fn default() -> Self {
        Self::new()
    }
}

impl GameText {
    /// Creates an empty manager, as `GameTextManager::GameTextManager` does.
    #[must_use]
    pub fn new() -> Self {
        Self {
            language: LANGUAGE_ID_US,
            global: BTreeMap::new(),
            map: BTreeMap::new(),
            missing: Vec::new(),
            failed: FAILED_TEXT.to_owned(),
        }
    }

    /// Language id of the loaded compiled table.
    #[must_use]
    pub fn language(&self) -> u32 {
        self.language
    }

    /// Sets the language id, as `getCSFInfo` records it from the header.
    pub fn set_language(&mut self, language: u32) {
        self.language = language;
    }

    /// Number of global labels.
    #[must_use]
    pub fn len(&self) -> usize {
        self.global.len()
    }

    /// Whether no global label is loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.global.is_empty()
    }

    /// Number of map labels.
    #[must_use]
    pub fn map_len(&self) -> usize {
        self.map.len()
    }

    /// Labels that were fetched but not found, in first-request order.
    #[must_use]
    pub fn missing_labels(&self) -> &[String] {
        &self.missing
    }

    /// Drops the map table (`reset`).
    pub fn reset(&mut self) {
        self.map.clear();
    }

    /// Adds compiled entries to the global table.
    pub fn add_csf_entries(&mut self, table: &[CsfEntry]) -> usize {
        table
            .iter()
            .map(|entry| {
                self.insert(
                    false,
                    Entry {
                        label: entry.label.clone(),
                        text: entry.text.clone(),
                        speech: entry.speech.clone(),
                    },
                )
            })
            .filter(|inserted| *inserted)
            .count()
    }

    /// Adds text entries to the global table.
    pub fn add_text_entries(&mut self, table: &[StringEntry]) -> usize {
        table
            .iter()
            .map(|entry| {
                self.insert(
                    false,
                    Entry {
                        label: entry.label.clone(),
                        text: entry.text.clone(),
                        speech: entry.speech.clone(),
                    },
                )
            })
            .filter(|inserted| *inserted)
            .count()
    }

    /// Parses a compiled table and merges it into the global table.
    ///
    /// # Errors
    ///
    /// Propagates [`CsfError`] from [`parse_csf`].
    pub fn load_csf(&mut self, bytes: &[u8]) -> Result<usize, CsfError> {
        let table = parse_csf(bytes)?;
        self.set_language(table.language);
        Ok(self.add_csf_entries(&table.entries))
    }

    /// Parses a text table and merges it into the global table.
    ///
    /// # Errors
    ///
    /// Propagates [`StrFileError`] from [`parse_string_table`].
    pub fn load_string_table(&mut self, source: &str) -> Result<usize, StrFileError> {
        let table = parse_string_table(source)?;
        Ok(self.add_text_entries(&table))
    }

    /// Parses the map text table (`initMapStringFile`) and replaces the map table.
    ///
    /// # Errors
    ///
    /// Propagates [`StrFileError`] from [`parse_string_table`].
    pub fn load_map_string_table(&mut self, source: &str) -> Result<usize, StrFileError> {
        let table = parse_string_table(source)?;
        self.map.clear();
        let mut inserted = 0;
        for entry in table {
            if self.insert(
                true,
                Entry {
                    label: entry.label,
                    text: entry.text,
                    speech: entry.speech,
                },
            ) {
                inserted += 1;
            }
        }
        Ok(inserted)
    }

    /// Loads the game's string table from the mounted assets.
    ///
    /// The text table wins when present, matching `GameTextManager::init`'s `m_useStringFile`
    /// branch; the compiled table is tried under the language directory and then at the root.
    ///
    /// # Errors
    ///
    /// Returns [`UiError::MissingStringTable`] when neither format is mounted, and the parse
    /// errors of whichever table was found.
    pub fn load_from_vfs(
        &mut self,
        vfs: &VirtualFileSystem,
        language: &str,
    ) -> Result<LoadedTable, UiError> {
        if let Some(bytes) = read(vfs, GLOBAL_STRING_FILE) {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let entries = self.load_string_table(&text)?;
            return Ok(LoadedTable {
                source: GLOBAL_STRING_FILE.to_owned(),
                entries,
                kind: StringTableKind::Text,
            });
        }
        for candidate in [
            GLOBAL_CSF_FILE.replace("{language}", language),
            GLOBAL_CSF_FILE.replace("{language}", "English"),
            "Data/Generals.csf".to_owned(),
        ] {
            if let Some(bytes) = read(vfs, &candidate) {
                let entries = self.load_csf(&bytes)?;
                return Ok(LoadedTable {
                    source: candidate,
                    entries,
                    kind: StringTableKind::Compiled,
                });
            }
        }
        Err(UiError::MissingStringTable)
    }

    /// Looks a label up case-insensitively, preferring the global table (`fetch`).
    #[must_use]
    pub fn lookup(&self, label: &str) -> Option<&str> {
        self.entry(label).map(|entry| entry.text.as_str())
    }

    /// Speech wave name of a label, if it has one.
    #[must_use]
    pub fn speech(&self, label: &str) -> Option<&str> {
        self.entry(label)
            .map(|entry| entry.speech.as_str())
            .filter(|speech| !speech.is_empty())
    }

    /// Fetches a label's text, returning the upstream "missing" text and recording the miss when
    /// the label is not present (`GameTextManager::fetch`).
    pub fn fetch(&mut self, label: &str) -> String {
        if let Some(text) = self.lookup(label) {
            return text.to_owned();
        }
        if self.global.is_empty() && self.map.is_empty() {
            return self.failed.clone();
        }
        let missing = format!("MISSING: '{label}'");
        if !self
            .missing
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&missing))
        {
            self.missing.push(missing.clone());
        }
        missing
    }

    /// Fetches a label's text, falling back to `substitute` (`fetchOrSubstitute`).
    pub fn fetch_or(&mut self, label: &str, substitute: &str) -> String {
        self.lookup(label)
            .map_or_else(|| substitute.to_owned(), str::to_owned)
    }

    /// Formats a label's text with printf-style arguments, or returns `None` when the label is
    /// absent (`fetchFormat`).
    #[must_use]
    pub fn fetch_format(&self, label: &str, args: &[FormatArg]) -> Option<String> {
        self.lookup(label).map(|text| format_text(text, args))
    }

    /// Formats a label's text, or formats `substitute_format` when the label is absent
    /// (`fetchOrSubstituteFormat`).
    #[must_use]
    pub fn fetch_or_format(
        &self,
        label: &str,
        substitute_format: &str,
        args: &[FormatArg],
    ) -> String {
        let format = self.lookup(label).unwrap_or(substitute_format);
        format_text(format, args)
    }

    /// Labels that start with `prefix`, in sorted order (`getStringsWithLabelPrefix`).
    #[must_use]
    pub fn labels_with_prefix(&self, prefix: &str) -> Vec<&str> {
        self.global
            .values()
            .chain(self.map.values())
            .filter(|entry| entry.label.starts_with(prefix))
            .map(|entry| entry.label.as_str())
            .collect()
    }

    fn entry(&self, label: &str) -> Option<&Entry> {
        let key = ascii_lowercase(label);
        self.global.get(&key).or_else(|| self.map.get(&key))
    }

    /// Inserts an entry, keeping the first definition of a label like the upstream manager.
    fn insert(&mut self, map_table: bool, entry: Entry) -> bool {
        let key = ascii_lowercase(&entry.label);
        let table = if map_table {
            &mut self.map
        } else {
            &mut self.global
        };
        if table.contains_key(&key) {
            return false;
        }
        table.insert(key, entry);
        true
    }

    /// Version word the compiled tables carry, exposed for the launcher's startup log.
    #[must_use]
    pub fn expected_csf_version(&self) -> u32 {
        CSF_VERSION
    }

    /// Signature word a compiled table must start with, exposed for diagnostics.
    #[must_use]
    pub fn csf_signature(&self) -> u32 {
        csf::CSF_ID
    }
}

fn ascii_lowercase(label: &str) -> String {
    label
        .chars()
        .map(|ch| ch.to_ascii_lowercase())
        .collect::<String>()
}

fn read(vfs: &VirtualFileSystem, path: &str) -> Option<Vec<u8>> {
    vfs.read(path).unwrap_or_default()
}

/// Formats `format` with printf-style arguments.
///
/// Supports `%d`/`%i`/`%u`/`%x`/`%X` (integers), `%f` (floats), `%s` (text), `%c` (characters),
/// `%%`, the `-`/`0`/`+` flags, a field width, and a precision for floats and text. A conversion
/// with no matching argument is emitted literally, which keeps a mismatched call visible instead of
/// panicking.
#[must_use]
pub fn format_text(format: &str, args: &[FormatArg]) -> String {
    let mut out = String::with_capacity(format.len());
    let mut args = args.iter();
    let mut chars = format.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        let mut spec = String::from("%");
        let mut left = false;
        let mut zero = false;
        let mut plus = false;
        while let Some(flag) = chars.peek() {
            match flag {
                '-' => left = true,
                '0' => zero = true,
                '+' => plus = true,
                _ => break,
            }
            spec.push(*flag);
            chars.next();
        }
        let mut width = String::new();
        while let Some(digit) = chars.peek().filter(|digit| digit.is_ascii_digit()) {
            width.push(*digit);
            spec.push(*digit);
            chars.next();
        }
        let mut precision = String::new();
        if chars.peek() == Some(&'.') {
            spec.push('.');
            chars.next();
            while let Some(digit) = chars.peek().filter(|digit| digit.is_ascii_digit()) {
                precision.push(*digit);
                spec.push(*digit);
                chars.next();
            }
        }
        let Some(conversion) = chars.next() else {
            out.push('%');
            break;
        };
        if conversion == '%' {
            out.push('%');
            continue;
        }
        let Some(argument) = args.next() else {
            out.push_str(&spec);
            out.push(conversion);
            continue;
        };
        let width: usize = width.parse().unwrap_or(0);
        let precision: usize = precision.parse().unwrap_or(0);
        let painted = match (conversion, argument) {
            ('d' | 'i', FormatArg::Int(value)) => {
                let sign = if plus && *value >= 0 { "+" } else { "" };
                format!("{sign}{value}")
            }
            ('u', FormatArg::Int(value)) => u64::try_from(*value).unwrap_or_default().to_string(),
            ('x', FormatArg::Int(value)) => {
                format!("{:x}", u64::try_from(*value).unwrap_or_default())
            }
            ('X', FormatArg::Int(value)) => {
                format!("{:X}", u64::try_from(*value).unwrap_or_default())
            }
            ('c', FormatArg::Char(value)) => value.to_string(),
            ('c', FormatArg::Int(value)) => u32::try_from(*value)
                .ok()
                .and_then(char::from_u32)
                .map_or_else(String::new, |value| value.to_string()),
            ('f', FormatArg::Float(value)) => {
                let digits = if precision == 0 { 6 } else { precision };
                format!("{value:.digits$}")
            }
            ('s', FormatArg::Text(value)) => truncate(value, precision),
            _ => {
                out.push_str(&spec);
                out.push(conversion);
                continue;
            }
        };
        let padded = pad(&painted, width, left, zero);
        out.push_str(&padded);
    }
    out
}

fn truncate(value: &str, precision: usize) -> String {
    if precision == 0 {
        return value.to_owned();
    }
    value.chars().take(precision).collect()
}

fn pad(value: &str, width: usize, left: bool, zero: bool) -> String {
    let length = value.chars().count();
    if length >= width {
        return value.to_owned();
    }
    let fill = width - length;
    let filler = if zero { '0' } else { ' ' };
    if left {
        format!("{value}{}", filler.to_string().repeat(fill))
    } else {
        format!("{}{value}", filler.to_string().repeat(fill))
    }
}
