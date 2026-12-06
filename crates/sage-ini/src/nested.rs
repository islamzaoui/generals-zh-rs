//! Nested-block INI reader for the definition families whose fields open their own sub-blocks.
//!
//! `sage-ini`'s [`sage_ini::parse_ini`] is flat: an inner `End` closes the surrounding block. The
//! upstream `FieldParse` tables for `FXList` and `ObjectCreationList` instead name a *nugget*
//! (for example `Sound` or `DeliverPayload`) whose parse callback immediately reads another field
//! table from the following lines until its own `End`. This module keeps that nesting.
//!
//! The rules mirror the flat parser, with one addition. Inside a block:
//!
//! * `End` closes the innermost open block.
//! * a line with a single token opens a child block of that kind, because that is exactly how an
//!   upstream nugget callback starts (`ini->initFromINIMulti(nugget, table)`), and a bare field
//!   name with no value carries no information for a table-driven reader;
//! * any other line is a `Key = value` entry, with `=` optional as upstream allows.
//!
//! The tokenizer is [`sage_ini::tokenizer::tokenize`], so quoting, escapes, and source lines match
//! the flat parser exactly.

use std::collections::BTreeMap;

use crate::IniEntry;
use crate::tokenizer::{TokenizeError, tokenize};

/// One block of a nested INI document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestedBlock {
    /// Block kind token as written.
    pub kind: String,
    /// Optional block name following the kind token.
    pub name: Option<String>,
    /// Field entries in source order, excluding child blocks.
    pub entries: Vec<IniEntry>,
    /// Child blocks in source order.
    pub children: Vec<NestedBlock>,
    /// 1-based source line of the block header.
    pub line: usize,
}

impl NestedBlock {
    /// Looks up a field by token, case-insensitively, keeping the first match.
    #[must_use]
    pub fn entry(&self, key: &str) -> Option<&IniEntry> {
        self.entries
            .iter()
            .find(|entry| entry.key.eq_ignore_ascii_case(key))
    }
}

/// A nested INI parsing failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NestedError {
    /// The tokenizer rejected the source.
    Tokenize(TokenizeError),
    /// A block header carried more than a kind and a name.
    InvalidHeader {
        /// 1-based source line.
        line: usize,
    },
    /// An `End` appeared with no block open.
    UnexpectedEnd {
        /// 1-based source line.
        line: usize,
    },
    /// The source ended with a block still open.
    UnexpectedEof {
        /// 1-based source line.
        line: usize,
    },
}

impl std::fmt::Display for NestedError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tokenize(error) => write!(formatter, "tokenizer error: {error}"),
            Self::InvalidHeader { line } => {
                write!(formatter, "invalid block header at line {line}")
            }
            Self::UnexpectedEnd { line } => write!(formatter, "unexpected End at line {line}"),
            Self::UnexpectedEof { line } => write!(formatter, "missing End after line {line}"),
        }
    }
}

impl std::error::Error for NestedError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Tokenize(error) => Some(error),
            _ => None,
        }
    }
}

/// Parses a nested INI document, returning its top-level blocks in source order.
///
/// # Errors
///
/// Returns [`NestedError`] for a tokenizer failure, an over-long header, an unmatched `End`, or a
/// block left open at end of input.
pub fn parse_nested(source: &str) -> Result<Vec<NestedBlock>, NestedError> {
    let tokens = tokenize(source).map_err(NestedError::Tokenize)?;
    let mut lines = BTreeMap::<usize, Vec<String>>::new();
    for token in tokens {
        lines.entry(token.line).or_default().push(token.value);
    }

    let mut stack: Vec<NestedBlock> = Vec::new();
    let mut roots: Vec<NestedBlock> = Vec::new();
    let mut last_line = 1;

    for (line, tokens) in lines {
        last_line = line;
        let Some(first) = tokens.first() else {
            continue;
        };
        if first.eq_ignore_ascii_case("End") {
            let Some(completed) = stack.pop() else {
                return Err(NestedError::UnexpectedEnd { line });
            };
            match stack.last_mut() {
                Some(parent) => parent.children.push(completed),
                None => roots.push(completed),
            }
            continue;
        }

        let opens_child = stack.last().is_some() && tokens.len() == 1;
        if stack.is_empty() || opens_child {
            if tokens.len() > 2 {
                return Err(NestedError::InvalidHeader { line });
            }
            stack.push(NestedBlock {
                kind: first.clone(),
                name: tokens.get(1).cloned(),
                entries: Vec::new(),
                children: Vec::new(),
                line,
            });
            continue;
        }

        let values_start = usize::from(tokens.get(1).is_some_and(|token| token == "=")) + 1;
        if let Some(block) = stack.last_mut() {
            block.entries.push(IniEntry {
                key: first.clone(),
                values: tokens.into_iter().skip(values_start).collect(),
                line,
            });
        }
    }

    if let Some(open) = stack.last() {
        return Err(NestedError::UnexpectedEof { line: open.line });
    }
    let _ = last_line;
    Ok(roots)
}

/// Failure while reading a nested definition file: either its structure or one typed field.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DefinitionError {
    /// The nested block structure is malformed.
    #[error(transparent)]
    Structure(#[from] NestedError),
    /// A definition table rejected a field of one block.
    #[error(transparent)]
    Field(#[from] crate::block::ParseError),
}

/// Applies a definition table to the own fields of one nested block, ignoring its header token.
///
/// Child blocks are not read here; each definition decides which sub-blocks it accepts and reads
/// them with this function, because upstream nugget and sub-block callbacks do the same.
///
/// # Errors
///
/// Returns the same errors as [`crate::block::parse_block`], with `file` as the source name.
pub fn parse_nested_fields<T: crate::block::IniBlockDef>(
    block: &NestedBlock,
    file: &str,
) -> Result<T, crate::block::ParseError> {
    let flat = crate::IniBlock {
        kind: T::BLOCK.to_owned(),
        name: block.name.clone(),
        entries: block.entries.clone(),
        source: file.to_owned(),
        line: block.line,
    };
    crate::block::parse_block(&flat)
}
