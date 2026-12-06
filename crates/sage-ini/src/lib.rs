//! SAGE INI loading: tokenization, preprocessing, block parsing, and field descriptors.
//!
//! The reader structure follows the pinned engine implementation in
//! Core/GameEngine/Source/Common/INI/INI.cpp and Core/GameEngine/Include/Common/INI.h.

#![warn(missing_docs)]

pub mod block;
pub mod control_bar_scheme;
pub mod nested;
pub mod parser;
pub mod preprocessor;
pub mod schema;
pub mod tokenizer;
pub mod value;

pub use block::{
    FieldSpec, IniBlockDef, NamedBlock, ParseError, UnknownField, parse_block, parse_block_lenient,
    parse_document, parse_document_as,
};
pub use control_bar_scheme::{
    ControlBarSchemeDefinition, ControlBarSchemeError, control_bar_schemes_from_document,
    parse_control_bar_schemes, select_control_bar_scheme,
};
pub use parser::{IniBlock, IniDocument, parse_ini, parse_preprocessed};
pub use preprocessor::{IniPreprocessor, PreprocessedIni, SourceLocation, preprocess_vfs};
pub use schema::{
    BlockSchema, FieldKind, FieldParse, IniValue, ParsedField, ParsedIniBlock, SchemaRegistry,
};

/// INI loading and parsing errors.
#[derive(Debug, thiserror::Error)]
pub enum IniError {
    /// A block reached end-of-file without its End token.
    #[error("unexpected EOF in '{file}' at line {line}")]
    UnexpectedEof {
        /// Source file path.
        file: String,
        /// 1-based line where parsing reached end-of-file.
        line: usize,
    },
    /// An End token appeared when no block was open.
    #[error("unexpected End token in '{file}' at line {line}")]
    UnexpectedEnd {
        /// Source file path.
        file: String,
        /// 1-based line containing the unmatched End token.
        line: usize,
    },
    /// A top-level block header has an invalid number of tokens.
    #[error("invalid block header in '{file}' at line {line}")]
    InvalidBlockHeader {
        /// Source file path.
        file: String,
        /// 1-based line containing the malformed header.
        line: usize,
    },
    /// A tokenizer error occurred.
    #[error("tokenization failed in '{file}': {source}")]
    Tokenize {
        /// Source file path.
        file: String,
        /// Underlying tokenizer error.
        #[source]
        source: tokenizer::TokenizeError,
    },
    /// A preprocessor directive is malformed or unsupported.
    #[error("preprocessor error in '{file}' at line {line}: {message}")]
    Preprocessor {
        /// Source file path.
        file: String,
        /// 1-based source line.
        line: usize,
        /// Description of the malformed or unsupported directive.
        message: String,
    },
    /// An included file could not be found or read.
    #[error("cannot include '{path}' from '{file}' at line {line}: {message}")]
    Include {
        /// Source file containing the include directive.
        file: String,
        /// Requested normalized include path.
        path: String,
        /// 1-based source line.
        line: usize,
        /// Include loader error detail.
        message: String,
    },
    /// An include cycle was detected.
    #[error("recursive INI include detected at '{path}'")]
    IncludeCycle {
        /// Canonical virtual path participating in the cycle.
        path: String,
    },
    /// Maximum include nesting was exceeded.
    #[error("INI include depth exceeded at '{path}'")]
    IncludeDepthExceeded {
        /// Canonical virtual path that exceeded the configured depth.
        path: String,
    },
    /// A block type is not registered by the engine.
    #[error("unknown INI block type '{kind}' in '{file}' at line {line}")]
    UnknownBlockType {
        /// Unrecognized top-level block token.
        kind: String,
        /// Source file path.
        file: String,
        /// 1-based source line.
        line: usize,
    },
    /// A field is not present in a strict field descriptor table.
    #[error("unknown field '{field}' in {kind} block in '{file}' at line {line}")]
    UnknownField {
        /// Block type token.
        kind: String,
        /// Unrecognized field token.
        field: String,
        /// Source file path.
        file: String,
        /// 1-based source line.
        line: usize,
    },
    /// A field value could not be converted by its descriptor.
    #[error("invalid value for '{field}' in {kind} block in '{file}' at line {line}: {message}")]
    InvalidFieldValue {
        /// Block type token.
        kind: String,
        /// Field token whose conversion failed.
        field: String,
        /// Source file path.
        file: String,
        /// 1-based source line.
        line: usize,
        /// Conversion error detail.
        message: String,
    },
    /// A VFS read failed while loading an INI or include.
    #[error(transparent)]
    Vfs(#[from] sage_vfs::VfsError),
}

/// Parsed INI field entry, retaining the original source line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniEntry {
    /// Field name.
    pub key: String,
    /// Raw value tokens.
    pub values: Vec<String>,
    /// 1-based source line.
    pub line: usize,
}

/// Loads, preprocesses, parses, and schema-dispatches one virtual INI file.
///
/// # Errors
///
/// Returns an error when VFS access, preprocessing, block parsing, or field conversion fails.
pub fn load_vfs(
    vfs: &sage_vfs::VirtualFileSystem,
    root_file: &str,
    registry: &SchemaRegistry,
) -> Result<Vec<ParsedIniBlock>, IniError> {
    let expanded = preprocess_vfs(vfs, root_file)?;
    let document = parse_preprocessed(&expanded)?;
    registry.parse_document(&document)
}
