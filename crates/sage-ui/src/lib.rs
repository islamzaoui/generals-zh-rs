//! SAGE `.wnd` UI layout parser, `GameWindow` gadget hierarchy, and `.csf` localization.
//!
//! Localization is the first landed layer (Phase 3.1): [`csf`] parses the compiled `Generals.csf`
//! string table, [`strfile`] parses the plain-text `.str` table the debug builds prefer, and
//! [`gametext`] is the `GameTextManager` label lookup over both, plus the map string table.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GameText.cpp` and
//! `Core/GameEngine/Include/GameClient/GameText.h`.

#![warn(missing_docs)]

pub mod csf;
pub mod gametext;
pub mod strfile;

pub use csf::{CsfEntry, CsfError, CsfTable, parse_csf};
pub use gametext::{FormatArg, GameText, LoadedTable, StringTableKind, format_text};
pub use strfile::{StrFileError, StringEntry, parse_string_table};

/// UI and localization errors.
#[derive(Debug, thiserror::Error)]
pub enum UiError {
    /// Invalid `.csf` string table.
    #[error("invalid CSF string table: {0}")]
    Csf(#[from] CsfError),
    /// Invalid `.str` string table.
    #[error("invalid string file: {0}")]
    StringFile(#[from] StrFileError),
    /// No string table exists in the mounted assets.
    #[error("no Generals string table is mounted")]
    MissingStringTable,
}

#[cfg(test)]
mod tests;
