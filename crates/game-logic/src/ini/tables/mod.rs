//! Typed definition tables, one module per INI definition family.
//!
//! Each module ports the `FieldParse` array of one definition type from the pinned upstream
//! source. A module exposes the definition struct (with upstream defaults), its
//! [`crate::ini::IniBlockDef`] table, and — where the upstream parser has dedicated callbacks —
//! the hand-written setters those rows use.

pub mod armor;
pub mod fx_list;
pub mod locomotor;
pub mod object;
pub mod object_creation_list;
pub mod particle;
pub mod player_template;
pub mod science;
pub mod special_power;
pub mod upgrade;
pub mod weapon;
