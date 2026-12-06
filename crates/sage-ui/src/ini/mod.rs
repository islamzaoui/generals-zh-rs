//! Typed INI definition tables owned by the UI layer (`GlobalLanguage`, `MappedImage`).
//!
//! Each module ports the `FieldParse` table of one definition type. They use the generic block
//! layer in `sage-ini`, so `sage-ui` does not depend on `game-logic`.

pub mod language;
pub mod mapped_image;

#[cfg(test)]
mod tests;

pub use language::GlobalLanguage;
pub use mapped_image::MappedImageDefinition;
