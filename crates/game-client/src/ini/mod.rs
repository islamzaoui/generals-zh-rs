//! Typed INI definition tables owned by the client layer (`GameClient/Input`, `GameClient`
//! weather and meta-map bindings).
//!
//! Each module ports the `FieldParse` table of one definition type over the generic block layer
//! in `sage-ini`.

pub mod command_map;
pub mod mouse;
pub mod weather;
#[cfg(test)]
mod tests;

pub use command_map::CommandMapEntry;
pub use mouse::MouseCursor;
pub use weather::WeatherSetting;
