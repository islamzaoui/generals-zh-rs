//! SAGE INI parser (`INI.cpp` 1:1 port): tokenization, `#include` / `#define`, and `FieldParse`.

#![warn(missing_docs)]

pub mod tokenizer;

/// INI parsing errors.
#[derive(Debug, thiserror::Error)]
pub enum IniError {
    /// Unexpected end of file or block.
    #[error("unexpected EOF in `{file}` at line {line}")]
    UnexpectedEof {
        /// Source file path.
        file: String,
        /// 1-based line number.
        line: usize,
    },
}

/// Parsed INI key-value token stream entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniEntry {
    /// Key name.
    pub key: String,
    /// Raw value tokens.
    pub values: Vec<String>,
}
