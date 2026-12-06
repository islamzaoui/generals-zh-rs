//! Typed `TransitionToOCL` / `TransitionToFX` rows of the `Bridge` block.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/Terrain/TerrainRoads.cpp`
//! (`TerrainRoadType::parseTransitionToOCL`, `TerrainRoadType::parseTransitionToFX`). The state
//! names are `TheBodyDamageTypeNames` (`GeneralsMD/Code/GameEngine/Include/GameLogic/Module/
//! BodyModule.h`), and the effect slot limit is `MAX_BRIDGE_BODY_FX`
//! (`Core/GameEngine/Include/GameClient/TerrainRoads.h`).
//!
//! The row form is `Transition:<Damage|Repair> ToState:<BODYSTATE> EffectNum:<1..=3> <OCL|FX>:<name>`,
//! with the four sub-tokens in that order, as upstream reads them with `getNextSubToken`.

/// Number of body-effect slots per damage state (`MAX_BRIDGE_BODY_FX`).
pub const MAX_BRIDGE_BODY_FX: usize = 3;

/// Upstream `TheBodyDamageTypeNames`, indexed by [`BodyDamageState::index`].
pub const BODY_DAMAGE_STATE_NAMES: &[&str] = &["PRISTINE", "DAMAGED", "REALLYDAMAGED", "RUBBLE"];

/// Body damage state named by a transition's `ToState` (`BodyDamageType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyDamageState {
    /// Unit appears in pristine condition.
    Pristine,
    /// Unit has been damaged.
    Damaged,
    /// Unit is extremely damaged.
    ReallyDamaged,
    /// Unit has been reduced to rubble.
    Rubble,
}

impl BodyDamageState {
    /// Upstream `BodyDamageType` index, matching [`BODY_DAMAGE_STATE_NAMES`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Pristine => 0,
            Self::Damaged => 1,
            Self::ReallyDamaged => 2,
            Self::Rubble => 3,
        }
    }

    /// Resolves a `ToState` token case-insensitively.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let index = BODY_DAMAGE_STATE_NAMES
            .iter()
            .position(|candidate| candidate.eq_ignore_ascii_case(name))?;
        [
            Self::Pristine,
            Self::Damaged,
            Self::ReallyDamaged,
            Self::Rubble,
        ]
        .get(index)
        .copied()
    }
}

/// Which bridge table a transition row fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionTarget {
    /// `TransitionToOCL`: the row names an object creation list (`OCL:`).
    ObjectCreationList,
    /// `TransitionToFX`: the row names an FX list (`FX:`).
    FxList,
}

/// Whether a transition row applies on damage or on repair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionKind {
    /// `Transition:Damage`.
    Damage,
    /// `Transition:Repair`.
    Repair,
}

/// One parsed bridge transition row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyTransition {
    /// Damage or repair direction.
    pub kind: TransitionKind,
    /// Body state the transition moves to.
    pub to_state: BodyDamageState,
    /// Zero-based effect slot, below [`MAX_BRIDGE_BODY_FX`] (upstream subtracts one from `EffectNum`).
    pub effect_index: usize,
    /// Table the name belongs to.
    pub target: TransitionTarget,
    /// Object creation list or FX list name, kept verbatim.
    pub name: String,
}

/// Parses the four sub-tokens of one transition row.
pub(super) fn parse_body_transition(
    values: &[String],
    target: TransitionTarget,
) -> Result<BodyTransition, String> {
    let [transition, to_state, effect, name_token] = values else {
        return Err(format!(
            "expected Transition, ToState, EffectNum, and a name, got {} values",
            values.len()
        ));
    };
    let name_key = match target {
        TransitionTarget::ObjectCreationList => "OCL",
        TransitionTarget::FxList => "FX",
    };

    let kind = match sub_token(transition, "Transition")? {
        value if value.eq_ignore_ascii_case("Damage") => TransitionKind::Damage,
        value if value.eq_ignore_ascii_case("Repair") => TransitionKind::Repair,
        value => return Err(format!("expected Damage or Repair, got '{value}'")),
    };
    let state_name = sub_token(to_state, "ToState")?;
    let to_state = BodyDamageState::from_name(state_name)
        .ok_or_else(|| format!("'{state_name}' is not a known body damage state"))?;

    let effect_number = sub_token(effect, "EffectNum")?
        .parse::<usize>()
        .map_err(|error| error.to_string())?;
    if !(1..=MAX_BRIDGE_BODY_FX).contains(&effect_number) {
        return Err(format!(
            "effect number must be between 1 and {MAX_BRIDGE_BODY_FX}, got {effect_number}"
        ));
    }

    Ok(BodyTransition {
        kind,
        to_state,
        effect_index: effect_number - 1,
        target,
        name: sub_token(name_token, name_key)?.to_owned(),
    })
}

/// Splits one `Key:Value` sub-token, requiring the expected key and a non-empty value.
fn sub_token<'a>(token: &'a str, key: &str) -> Result<&'a str, String> {
    let (label, value) = token
        .split_once(':')
        .ok_or_else(|| format!("expected {key}:<value>, got '{token}'"))?;
    if !label.eq_ignore_ascii_case(key) {
        return Err(format!("expected {key}:<value>, got '{token}'"));
    }
    if value.is_empty() {
        return Err(format!("{key} has no value"));
    }
    Ok(value)
}
