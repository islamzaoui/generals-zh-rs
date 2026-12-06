//! Field tables, the [`IniBlockDef`] contract, and block parsing.
//!
//! Ported from: `Core/GameEngine/Source/Common/INI/INI.cpp` (`INI::initFromINI`,
//! `INI::findField`) and `Core/GameEngine/Include/Common/INI.h` (`FieldParse`).
//!
//! A `FieldParse` row in C++ is `{ token, parseFn, userData, offset }`. Here it is a
//! [`FieldSpec`] of `{ name, set }`, where `set` is a typed Rust function that writes the field of
//! the concrete definition struct. Definitions declare their table with the [`ini_block!`] macro,
//! which also generates the struct, its upstream `Default` values, and the table.

use crate::{IniBlock, IniDocument};

use crate::value::FieldError;

/// One entry of a definition's field table.
pub struct FieldSpec<T> {
    /// Exact INI token, e.g. `Speed`.
    pub name: &'static str,
    /// Typed setter for the field this row targets.
    pub set: fn(&mut T, &[String]) -> Result<(), FieldError>,
}

/// A definition block with its ported field table.
pub trait IniBlockDef: Default + Sized + 'static {
    /// Exact top-level block token, e.g. `Weapon`.
    const BLOCK: &'static str;

    /// Field table for the block, in upstream order.
    const FIELDS: &'static [FieldSpec<Self>];
}

/// One parsed definition together with the name written on its block header.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedBlock<T> {
    /// Name token following the block type, when the block has one.
    pub name: Option<String>,
    /// Parsed definition.
    pub value: T,
}

/// A field that the definition's table does not declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownField {
    /// Block token.
    pub block: String,
    /// Field token as written in the file.
    pub field: String,
    /// Source file the block came from.
    pub source: String,
    /// 1-based line of the field.
    pub line: usize,
}

/// Failure while parsing a definition block.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ParseError {
    /// The block token does not match the definition's table.
    #[error("block '{found}' cannot be parsed as a '{expected}' block")]
    WrongBlock {
        /// Token required by the table.
        expected: &'static str,
        /// Token found in the file.
        found: String,
    },
    /// The block declares a field the table does not know.
    #[error("unknown field '{field}' in {block} block at {file}:{line}")]
    UnknownField {
        /// Block token.
        block: String,
        /// Field token as written in the file.
        field: String,
        /// Source file the block came from.
        file: String,
        /// 1-based line of the field.
        line: usize,
    },
    /// A known field carried a value the typed conversion rejected.
    #[error("{block}.{field} at {file}:{line}: {value}")]
    Field {
        /// Block token.
        block: String,
        /// Field token.
        field: String,
        /// Source file the block came from.
        file: String,
        /// 1-based line of the field.
        line: usize,
        /// Conversion failure for the value.
        #[source]
        value: FieldError,
    },
}

impl ParseError {
    /// Turns an [`UnknownField`] diagnostic into the matching error.
    #[must_use]
    pub fn from_unknown(field: UnknownField) -> Self {
        Self::UnknownField {
            block: field.block,
            field: field.field,
            file: field.source,
            line: field.line,
        }
    }
}

/// Parses one block, rejecting unknown fields and malformed values.
///
/// Values start from the definition's `Default` and each field in the block overrides it, so a
/// later duplicate of the same token wins, matching `INI::initFromINI`.
///
/// # Errors
///
/// Returns [`ParseError::WrongBlock`] for a mismatched block token,
/// [`ParseError::UnknownField`] for a field the table does not declare, and
/// [`ParseError::Field`] when a value fails its typed conversion.
pub fn parse_block<T: IniBlockDef>(block: &IniBlock) -> Result<T, ParseError> {
    let (value, unknown) = parse_block_lenient(block)?;
    match unknown.into_iter().next() {
        Some(field) => Err(ParseError::from_unknown(field)),
        None => Ok(value),
    }
}

/// Parses one block over an existing base value, rejecting unknown fields and malformed values.
///
/// # Errors
///
/// Returns the same errors as [`parse_block`], applied over `base`.
pub fn parse_block_from<T: IniBlockDef>(block: &IniBlock, base: T) -> Result<T, ParseError> {
    let (value, unknown) = parse_block_lenient_from(block, base)?;
    match unknown.into_iter().next() {
        Some(field) => Err(ParseError::from_unknown(field)),
        None => Ok(value),
    }
}

/// Parses one block, returning unknown fields as diagnostics instead of failing.
///
/// # Errors
///
/// Returns [`ParseError::WrongBlock`] for a mismatched block token and [`ParseError::Field`] when
/// a known field's value fails its typed conversion.
pub fn parse_block_lenient<T: IniBlockDef>(
    block: &IniBlock,
) -> Result<(T, Vec<UnknownField>), ParseError> {
    parse_block_lenient_from(block, T::default())
}

/// Parses one block over an existing base value, returning unknown fields as diagnostics.
///
/// This is the `(*track) = (*defaultInfo)` step of upstream `INI::parseMusicTrackDefinition`:
/// the caller supplies the record to copy, and each field in the block overrides it.
///
/// # Errors
///
/// Returns [`ParseError::WrongBlock`] for a mismatched block token and [`ParseError::Field`] when
/// a known field's value fails its typed conversion.
pub fn parse_block_lenient_from<T: IniBlockDef>(
    block: &IniBlock,
    base: T,
) -> Result<(T, Vec<UnknownField>), ParseError> {
    if block.kind != T::BLOCK {
        return Err(ParseError::WrongBlock {
            expected: T::BLOCK,
            found: block.kind.clone(),
        });
    }

    let mut value = base;
    let mut unknown = Vec::new();
    for entry in &block.entries {
        let Some(spec) = T::FIELDS.iter().find(|spec| spec.name == entry.key) else {
            unknown.push(UnknownField {
                block: block.kind.clone(),
                field: entry.key.clone(),
                source: block.source.clone(),
                line: entry.line,
            });
            continue;
        };
        (spec.set)(&mut value, &entry.values).map_err(|error| ParseError::Field {
            block: block.kind.clone(),
            field: entry.key.clone(),
            file: block.source.clone(),
            line: entry.line,
            value: error,
        })?;
    }
    Ok((value, unknown))
}

/// Parses every block of the definition's kind from a document, in source order.
///
/// Blocks of other kinds are skipped, because one INI file can hold several definition types.
///
/// # Errors
///
/// Returns the first [`ParseError::Field`] encountered.
pub fn parse_document<T: IniBlockDef>(
    document: &IniDocument,
) -> Result<Vec<NamedBlock<T>>, ParseError> {
    let blocks: Vec<&IniBlock> = document
        .blocks
        .iter()
        .filter(|block| block.kind == T::BLOCK)
        .collect();
    blocks
        .into_iter()
        .map(|block| parse_block(block))
        .collect::<Vec<Result<T, ParseError>>>()
        .into_iter()
        .zip(
            document
                .blocks
                .iter()
                .filter(|block| block.kind == T::BLOCK)
                .map(|block| block.name.clone()),
        )
        .map(|(value, name)| value.map(|value| NamedBlock { name, value }))
        .collect()
}

/// Declares a definition struct, its upstream defaults, and its `FieldParse` table.
///
/// ```ignore
/// ini_block! {
///     /// Science definition.
///     pub struct ScienceInfo : "Science" {
///         /// Whether the science can be granted.
///         "IsGrantable" => is_grantable: bool, boolean = false;
///     }
///     custom {
///         "Armor" => parse_armor_coefficients,
///     }
/// }
/// ```
///
/// The optional `custom` section adds rows whose setter is a hand-written
/// `fn(&mut Self, &[String]) -> Result<(), FieldError>`, for fields whose upstream parser is a
/// dedicated callback rather than a scalar scan.
#[macro_export]
macro_rules! ini_block {
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident : $block:literal {
            $(
                $(#[$fmeta:meta])*
                $token:literal => $field:ident : $ty:ty, $conv:ident $( ( $($arg:expr),* ) )? = $default:expr;
            )*
        }
        custom {
            $( $ctoken:literal => $csetter:path ),* $(,)?
        }
    ) => {
        $crate::ini_block!(@struct $(#[$meta])* $vis $name { $($(#[$fmeta])* $field : $ty,)* });
        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default,)* }
            }
        }
        impl $crate::block::IniBlockDef for $name {
            const BLOCK: &'static str = $block;
            const FIELDS: &'static [$crate::block::FieldSpec<Self>] = &[
                $($crate::block::FieldSpec {
                    name: $token,
                    set: |target, values| {
                        target.$field = $crate::ini_convert!($conv, values $(, $($arg),*)?)?;
                        Ok(())
                    },
                },)*
                $($crate::block::FieldSpec { name: $ctoken, set: $csetter },)*
            ];
        }
    };
    (
        $(#[$meta:meta])*
        $vis:vis struct $name:ident : $block:literal {
            $(
                $(#[$fmeta:meta])*
                $token:literal => $field:ident : $ty:ty, $conv:ident $( ( $($arg:expr),* ) )? = $default:expr;
            )*
        }
    ) => {
        $crate::ini_block!(@struct $(#[$meta])* $vis $name { $($(#[$fmeta])* $field : $ty,)* });
        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default,)* }
            }
        }
        impl $crate::block::IniBlockDef for $name {
            const BLOCK: &'static str = $block;
            const FIELDS: &'static [$crate::block::FieldSpec<Self>] = &[
                $($crate::block::FieldSpec {
                    name: $token,
                    set: |target, values| {
                        target.$field = $crate::ini_convert!($conv, values $(, $($arg),*)?)?;
                        Ok(())
                    },
                },)*
            ];
        }
    };
    (@struct $(#[$meta:meta])* $vis:vis $name:ident { $($(#[$fmeta:meta])* $field:ident : $ty:ty,)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        // Upstream keeps these definition fields as independent bools and parses each token
        // separately, so the struct mirrors that shape rather than packing bitfields.
        #[allow(clippy::struct_excessive_bools)]
        $vis struct $name {
            $($(#[$fmeta])* $vis $field: $ty,)*
        }
    };
}

/// Converts one field's tokens using the named conversion.
#[macro_export]
macro_rules! ini_convert {
    (boolean, $values:expr) => {
        $crate::value::parse_bool($values)
    };
    (integer, $values:expr) => {
        $crate::value::parse_int($values)
    };
    (integer, $values:expr, $min:expr, $max:expr) => {
        $crate::value::parse_int_range($values, $min, $max)
    };
    (unsigned, $values:expr) => {
        $crate::value::parse_uint($values)
    };
    (unsigned, $values:expr, $min:expr, $max:expr) => {
        $crate::value::parse_uint_range($values, $min, $max)
    };
    (decimal, $values:expr) => {
        $crate::value::parse_real($values)
    };
    (decimal, $values:expr, $min:expr, $max:expr) => {
        $crate::value::parse_real_range($values, $min, $max)
    };
    (percent, $values:expr) => {
        $crate::value::parse_percent($values)
    };
    (percent, $values:expr, $min:expr, $max:expr) => {
        $crate::value::parse_percent_range($values, $min, $max)
    };
    (angle, $values:expr) => {
        $crate::value::parse_angle($values)
    };
    (duration, $values:expr) => {
        $crate::value::parse_duration_frames($values)
    };
    (text, $values:expr) => {
        $crate::value::parse_text($values)
    };
    (optional_text, $values:expr) => {
        $crate::value::parse_optional_text($values)
    };
    (names, $values:expr) => {
        $crate::value::parse_names($values)
    };
    (phrase_symbol, $values:expr) => {
        $crate::value::parse_phrase_symbol($values)
    };
    (symbol, $values:expr) => {
        $crate::value::parse_symbol($values)
    };
    (icoord2, $values:expr) => {
        $crate::value::parse_icoord2($values)
    };
    (coord3, $values:expr) => {
        $crate::value::parse_coord3($values)
    };
    (rgba, $values:expr) => {
        $crate::value::parse_rgba($values)
    };
    (pair, $values:expr) => {
        $crate::value::parse_real_pair($values)
    };
    (durations, $values:expr) => {
        $crate::value::parse_duration_list($values)
    };
}

/// Parses every block whose token is `kind` with the table `T`, in source order.
///
/// Several upstream block tokens share one field table (for example `MusicTrack` and `DialogEvent`
/// both read the `AudioEvent` rows). The caller names the token that appears in the file, and the
/// block is parsed as `T`.
///
/// # Errors
///
/// Returns the first [`ParseError`] encountered.
pub fn parse_document_as<T: IniBlockDef>(
    document: &crate::IniDocument,
    kind: &str,
) -> Result<Vec<NamedBlock<T>>, ParseError> {
    document
        .blocks
        .iter()
        .filter(|block| block.kind == kind)
        .map(|block| {
            let retokened = crate::IniBlock {
                kind: T::BLOCK.to_owned(),
                ..block.clone()
            };
            parse_block::<T>(&retokened).map(|value| NamedBlock {
                name: block.name.clone(),
                value,
            })
        })
        .collect()
}
