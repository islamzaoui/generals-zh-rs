//! Plain-text `.str` string table reader.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GameText.cpp` (`getStringCount`,
//! `parseStringFile`, `parseMapStringFile`, `readLine`, `readChar`, `readToEndOfQuote`,
//! `translateCopy`, `removeLeadingAndTrailing`).
//!
//! The text form is one block per label:
//!
//! ```text
//! GUI:ExampleLabel
//! "Quoted text that may continue\non the next line" example_wave
//! END
//! ```
//!
//! `//` lines are comments, a block ends at `END`, the first quoted string of a block is the
//! label's text, and the word after the closing quote is the speech wave name. Escape sequences
//! are the upstream set (`\\`, `\'`, `\"`, `\?`, `\t`, `\n`); any other escaped character stands
//! for itself. A wave name that ends in a digit gets an `e` appended, matching `readToEndOfQuote`.

use crate::csf::strip_spaces;

/// One localized string from a text table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringEntry {
    /// Label used by `fetch`.
    pub label: String,
    /// Text of the block's first quoted string.
    pub text: String,
    /// Speech wave name that followed the quoted string, empty when there is none.
    pub speech: String,
}

/// Why a `.str` table could not be read.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum StrFileError {
    /// A label block reached end of input without `END`.
    #[error("label {label:?} has no END line")]
    UnexpectedEnd {
        /// Label of the unterminated block.
        label: String,
    },
    /// A quoted string was opened but never closed.
    #[error("label {label:?} has an unterminated quoted string")]
    UnterminatedString {
        /// Label of the block.
        label: String,
    },
}

/// Parses a plain-text `.str` table.
///
/// Duplicate labels keep the first definition, which is what the upstream manager does after its
/// debug assertion. A label with no quoted string is kept with empty text.
///
/// # Errors
///
/// Returns [`StrFileError`] when a block is missing `END` or a quoted string is not closed.
pub fn parse_string_table(source: &str) -> Result<Vec<StringEntry>, StrFileError> {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let mut entries: Vec<StringEntry> = Vec::new();

    while let Some(line) = lines.next() {
        if line.starts_with("//") {
            continue;
        }
        if line.eq_ignore_ascii_case("END") {
            continue;
        }
        let label = line.to_owned();
        let mut text: Option<String> = None;
        let mut speech = String::new();
        let mut terminated = false;

        for body in lines.by_ref() {
            if body.eq_ignore_ascii_case("END") {
                terminated = true;
                break;
            }
            if body.starts_with("//") || !body.starts_with('"') || text.is_some() {
                continue;
            }
            let (raw, tail) = read_quoted(body, &label)?;
            if text.is_none() {
                text = Some(strip_spaces(&translate_escapes(&raw)));
                speech = parse_wave_name(tail);
            }
        }

        if !terminated {
            return Err(StrFileError::UnexpectedEnd { label });
        }
        let entry = StringEntry {
            label: label.clone(),
            text: text.unwrap_or_default(),
            speech,
        };
        if !entries
            .iter()
            .any(|existing| existing.label.eq_ignore_ascii_case(&label))
        {
            entries.push(entry);
        }
    }

    Ok(entries)
}

/// Reads the quoted string at the start of `body`, returning its raw text and the rest of the line.
fn read_quoted<'a>(body: &'a str, label: &str) -> Result<(String, &'a str), StrFileError> {
    let mut out = String::new();
    let mut escaped = false;
    let mut iterator = body.char_indices();
    // Skip the opening quote.
    iterator.next();
    for (index, ch) in iterator {
        if escaped {
            out.push('\\');
            out.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => return Ok((out, &body[index + ch.len_utf8()..])),
            _ => out.push(ch),
        }
    }
    Err(StrFileError::UnterminatedString {
        label: label.to_owned(),
    })
}

/// Applies the upstream escape translation (`translateCopy`).
fn translate_escapes(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('\\') => out.push('\\'),
            Some('\'') => out.push('\''),
            Some('"') => out.push('"'),
            Some('?') => out.push('?'),
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some(other) => out.push(other),
            None => break,
        }
    }
    out
}

/// Reads the speech wave name after a quoted string (`readToEndOfQuote`'s second half).
fn parse_wave_name(tail: &str) -> String {
    let mut name = String::new();
    let mut started = false;
    for ch in tail.chars() {
        if !started {
            if ch.is_whitespace() || ch == '=' {
                continue;
            }
            started = true;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' {
            name.push(ch);
        } else {
            break;
        }
    }
    if name.chars().last().is_some_and(|ch| ch.is_ascii_digit()) {
        name.push('e');
    }
    name
}
