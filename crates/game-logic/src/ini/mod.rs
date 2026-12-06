//! Typed INI field parsing for game-logic definition blocks.
//!
//! Ported from: the `FieldParse` dispatch in `Core/GameEngine/Source/Common/INI/INI.cpp`
//! (`INI::initFromINI`, `INI::parseBool`/`parseInt`/`parseReal`/`parsePercentToReal`/
//! `parseAngleReal`/`parseDurationUnsignedInt`/`parseAsciiString`/`parseIndexList`) and the
//! per-definition tables listed in [`tables`].
//!
//! Upstream wires each field to a C++ function pointer plus a byte offset into the target object.
//! This port keeps the same shape with safe Rust: a [`FieldSpec`] carries the INI token and a
//! typed setter, an [`IniBlockDef`] carries the block token and its table, and
//! [`parse_block`] applies every field of the block on top of the struct's `Default` values.
//!
//! Deliberate deviations, all required by the port's ground rules:
//!
//! * Ranges are clamped where the field table declares them (`integer(min, max)`,
//!   `decimal(min, max)`); upstream stores the raw value and clamps inside game logic. Clamping
//!   here keeps the parsed definition inside the same interval the game enforces, and the
//!   unclamped value is reported through [`value::FieldError::Range`] instead of silently
//!   wrapping when it cannot be represented.
//! * Symbolic fields resolve names case-insensitively. Upstream `scanIndexList` and
//!   `parseBitString` are case-sensitive; the shipped INI data is consistently upper-case, so
//!   accepting either case cannot change a valid file's meaning.
//! * Reference-typed fields (`FireFX`, `ProjectileDetonationFX`, `HistoricBonusWeapon`, …) keep
//!   the referenced template name as text until the referenced stores exist in Phase 4/5.
//! * Unknown fields are typed errors by default ([`ParseError::UnknownField`]); the lenient entry
//!   points return them as diagnostics so a loader can report every unknown field of a file.

// The generic block layer (`FieldSpec`, `IniBlockDef`, `parse_block`, value conversions, nested
// reader) lives in `sage-ini`, so UI and audio crates can declare their own tables too.
pub use sage_ini::{block, nested, value};

pub mod enums;
#[cfg(test)]
mod nested_tests;
pub mod tables;
#[cfg(test)]
mod tests;

pub use block::{
    FieldSpec, IniBlockDef, NamedBlock, ParseError, UnknownField, parse_block, parse_block_lenient,
    parse_document,
};
pub use value::FieldError;
