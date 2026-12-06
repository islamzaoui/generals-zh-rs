//! Typed INI definition tables owned by the client layer (`GameClient/Input`, `GameClient`
//! weather and meta-map bindings).
//!
//! Each module ports the `FieldParse` table of one definition type over the generic block layer
//! in `sage-ini`.

pub mod command_map;
pub mod draw_group_info;
pub mod mouse;
#[cfg(test)]
mod tests;
pub mod weather;

pub use command_map::CommandMapEntry;
pub use draw_group_info::{DrawGroupInfo, DrawOffset};
pub use mouse::MouseCursor;
pub use weather::WeatherSetting;
