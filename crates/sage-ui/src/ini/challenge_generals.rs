//! `ChallengeGenerals` blocks: the Generals Challenge persona roster.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GUI/ChallengeGenerals.cpp`
//! (`ChallengeGenerals::s_fieldParseTable`, `ChallengeGenerals::parseGeneralPersona`,
//! `INI::parseChallengeModeDefinition`) and `Core/GameEngine/Include/GameClient/ChallengeGenerals.h`
//! (`NUM_GENERALS`).
//!
//! Each `GeneralPersona<N>` sub-block fills slot `N`. Portrait and sound fields are kept as names:
//! the mapped images and sound events resolve through their own stores.

use sage_ini::block::ParseError;
use sage_ini::nested::{DefinitionError, parse_nested, parse_nested_fields};

/// Number of persona slots (`NUM_GENERALS`).
pub const GENERAL_PERSONA_COUNT: usize = 12;

sage_ini::ini_block! {
    /// One Generals Challenge persona (`GeneralPersona<N>`).
    pub struct GeneralPersonaDefinition : "GeneralPersona" {
        /// Whether the persona is selectable from the start (`StartsEnabled`).
        "StartsEnabled" => starts_enabled: bool, boolean = false;
        /// Biography name string label (`BioNameString`).
        "BioNameString" => bio_name: String, text = String::new();
        /// Biography date-of-birth string label (`BioDOBString`).
        "BioDOBString" => bio_dob: String, text = String::new();
        /// Biography birthplace string label (`BioBirthplaceString`).
        "BioBirthplaceString" => bio_birthplace: String, text = String::new();
        /// Biography strategy string label (`BioStrategyString`).
        "BioStrategyString" => bio_strategy: String, text = String::new();
        /// Biography rank string label (`BioRankString`).
        "BioRankString" => bio_rank: String, text = String::new();
        /// Biography branch string label (`BioBranchString`).
        "BioBranchString" => bio_branch: String, text = String::new();
        /// Biography class number string label (`BioClassNumberString`).
        "BioClassNumberString" => bio_class_number: String, text = String::new();
        /// Small portrait mapped-image name (`BioPortraitSmall`).
        "BioPortraitSmall" => portrait_small: String, text = String::new();
        /// Large portrait mapped-image name (`BioPortraitLarge`).
        "BioPortraitLarge" => portrait_large: String, text = String::new();
        /// Campaign name this persona unlocks (`Campaign`).
        "Campaign" => campaign: String, text = String::new();
        /// Player template name this persona plays (`PlayerTemplate`).
        "PlayerTemplate" => player_template: String, text = String::new();
        /// Left portrait movie name (`PortraitMovieLeftName`).
        "PortraitMovieLeftName" => portrait_movie_left: String, text = String::new();
        /// Right portrait movie name (`PortraitMovieRightName`).
        "PortraitMovieRightName" => portrait_movie_right: String, text = String::new();
        /// Mapped-image name shown on defeat (`DefeatedImage`).
        "DefeatedImage" => defeated_image: String, text = String::new();
        /// Mapped-image name shown on victory (`VictoriousImage`).
        "VictoriousImage" => victorious_image: String, text = String::new();
        /// Defeat string label (`DefeatedString`).
        "DefeatedString" => defeated_string: String, text = String::new();
        /// Victory string label (`VictoriousString`).
        "VictoriousString" => victorious_string: String, text = String::new();
        /// Selection sound event name (`SelectionSound`).
        "SelectionSound" => selection_sound: String, text = String::new();
        /// First taunt sound event name (`TauntSound1`).
        "TauntSound1" => taunt_sound_1: String, text = String::new();
        /// Second taunt sound event name (`TauntSound2`).
        "TauntSound2" => taunt_sound_2: String, text = String::new();
        /// Third taunt sound event name (`TauntSound3`).
        "TauntSound3" => taunt_sound_3: String, text = String::new();
        /// Win sound event name (`WinSound`).
        "WinSound" => win_sound: String, text = String::new();
        /// Loss sound event name (`LossSound`).
        "LossSound" => loss_sound: String, text = String::new();
        /// Preview sound event name (`PreviewSound`).
        "PreviewSound" => preview_sound: String, text = String::new();
        /// Name sound event name (`NameSound`).
        "NameSound" => name_sound: String, text = String::new();
    }
}

/// The persona roster, one slot per `GeneralPersona<N>`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChallengeGenerals {
    /// Persona slots, indexed by `N`.
    pub personas: [GeneralPersonaDefinition; GENERAL_PERSONA_COUNT],
}

/// Parses every `ChallengeGenerals` block of one INI source into a single roster.
///
/// Upstream loads these blocks into one global collection, so later blocks overwrite earlier slots.
///
/// # Errors
///
/// Returns [`DefinitionError`] for malformed nesting, a persona index outside the roster, or a
/// rejected field.
pub fn parse_challenge_generals(
    source: &str,
    file: &str,
) -> Result<ChallengeGenerals, DefinitionError> {
    let mut roster = ChallengeGenerals::default();
    for block in parse_nested(source)?
        .iter()
        .filter(|block| block.kind == "ChallengeGenerals")
    {
        for child in &block.children {
            let slot = persona_slot(&child.kind).filter(|slot| *slot < GENERAL_PERSONA_COUNT);
            let Some(slot) = slot else {
                return Err(ParseError::UnknownField {
                    block: "ChallengeGenerals".to_owned(),
                    field: child.kind.clone(),
                    file: file.to_owned(),
                    line: child.line,
                }
                .into());
            };
            roster.personas[slot] = parse_nested_fields(child, file)?;
        }
    }
    Ok(roster)
}

/// Returns `N` for a `GeneralPersona<N>` token.
fn persona_slot(token: &str) -> Option<usize> {
    let digits = token.strip_prefix("GeneralPersona")?;
    digits.parse().ok()
}
