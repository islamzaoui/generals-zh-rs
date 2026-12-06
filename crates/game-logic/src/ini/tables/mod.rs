//! Typed definition tables, one module per INI definition family.
//!
//! Each module ports the `FieldParse` array of one definition type from the pinned upstream
//! source. A module exposes the definition struct (with upstream defaults), its
//! [`crate::ini::IniBlockDef`] table, and — where the upstream parser has dedicated callbacks —
//! the hand-written setters those rows use.

pub mod armor;
pub mod audio_event;
pub mod command_map;
pub mod fx_list;
pub mod language;
pub mod locomotor;
pub mod mapped_image;
pub mod mouse;
pub mod object;
pub mod object_creation_list;
pub mod particle;
pub mod player_template;
pub mod science;
pub mod special_power;
pub mod upgrade;
pub mod video;
pub mod weapon;
pub mod weather;
