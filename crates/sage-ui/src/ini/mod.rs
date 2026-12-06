//! Typed INI definition tables owned by the UI layer (`GameClient/GUI`, `GlobalLanguage`,
//! `MappedImage`, `Animation`, `WindowTransition`, `HeaderTemplate`, `ShellMenuScheme`,
//! `ChallengeGenerals`).
//!
//! Each module ports the `FieldParse` table of one definition type. They use the generic block
//! layer in `sage-ini`, so `sage-ui` does not depend on `game-logic`.

pub mod anim2d;
pub mod challenge_generals;
pub mod header_template;
pub mod language;
pub mod mapped_image;
pub mod shell_menu_scheme;
pub mod window_transition;

#[cfg(test)]
mod tests;

pub use anim2d::{Anim2DMode, Anim2DTemplateDefinition};
pub use challenge_generals::{
    ChallengeGenerals, GeneralPersonaDefinition, parse_challenge_generals,
};
pub use header_template::HeaderTemplateDefinition;
pub use language::GlobalLanguage;
pub use mapped_image::MappedImageDefinition;
pub use shell_menu_scheme::{
    ShellMenuScheme, ShellMenuSchemeImage, ShellMenuSchemeLine, parse_shell_menu_schemes,
};
pub use window_transition::{
    TransitionWindowDefinition, WindowTransitionGroup, parse_window_transitions,
};
