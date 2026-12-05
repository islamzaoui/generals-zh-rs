//! Symbolic enum name tables used by the typed INI tables.
//!
//! Ported from: `Core/GameEngine/Include/GameLogic/Damage.h` (`DamageType`, `DeathType`) and the
//! `BitFlags` name tables the INI scanner resolves against (`INI::parseIndexList`,
//! `KindOfMaskType`, `DamageTypeFlags`).
//!
//! Upstream generates the name tables from the enum identifiers, so the INI spelling is the
//! identifier without its type prefix, e.g. `DAMAGE_SMALL_ARMS` is written `SMALL_ARMS` and
//! `DEATH_CRUSHED` is written `CRUSHED`.

/// One symbolic value that an INI field can name.
pub trait IniEnum: Copy + PartialEq + Default + 'static {
    /// Symbol kind reported in [`crate::ini::FieldError::UnknownName`].
    const KIND: &'static str;

    /// Name/value pairs, in upstream declaration order.
    const NAMES: &'static [(&'static str, Self)];

    /// Resolves a name case-insensitively.
    #[must_use]
    fn from_name(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(candidate, _)| candidate.eq_ignore_ascii_case(name))
            .map(|(_, value)| *value)
    }

    /// Returns the canonical name of this value, or an empty string when it has none.
    #[must_use]
    fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(_, value)| *value == self)
            .map_or("", |(name, _)| *name)
    }
}

/// Damage class (`DamageType` in `Damage.h`).
///
/// The discriminants match upstream, because `ArmorTemplate` indexes its damage coefficients by
/// this value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum DamageType {
    /// Explosive blast.
    #[default]
    Explosion = 0,
    /// Crushing impact.
    Crush = 1,
    /// Armor-piercing round.
    ArmorPiercing = 2,
    /// Small-arms fire.
    SmallArms = 3,
    /// Gatling fire.
    Gattling = 4,
    /// Radiation.
    Radiation = 5,
    /// Flame.
    Flame = 6,
    /// Laser.
    Laser = 7,
    /// Sniper shot.
    Sniper = 8,
    /// Poison.
    Poison = 9,
    /// Healing (negative damage).
    Healing = 10,
    /// Damage that armor cannot resist.
    Unresistable = 11,
    /// Water.
    Water = 12,
    /// Transport deployment.
    Deploy = 13,
    /// Surrender.
    Surrender = 14,
    /// Hacking.
    Hack = 15,
    /// Pilot kill.
    KillPilot = 16,
    /// Game penalty.
    Penalty = 17,
    /// Falling damage.
    Falling = 18,
    /// Melee.
    Melee = 19,
    /// Mine/bomb disarming.
    Disarm = 20,
    /// Hazard cleanup.
    HazardCleanup = 21,
    /// Particle beam.
    ParticleBeam = 22,
    /// Toppling damage.
    Toppling = 23,
    /// Infantry missile.
    InfantryMissile = 24,
    /// Aurora bomb.
    AuroraBomb = 25,
    /// Land mine.
    LandMine = 26,
    /// Jet missiles.
    JetMissiles = 27,
    /// Stealth-jet missiles.
    StealthjetMissiles = 28,
    /// Molotov cocktail.
    MolotovCocktail = 29,
}

/// Number of damage classes (`DAMAGE_NUM_TYPES`).
pub const DAMAGE_TYPE_COUNT: usize = 30;

impl IniEnum for DamageType {
    const KIND: &'static str = "damage type";

    const NAMES: &'static [(&'static str, Self)] = &[
        ("EXPLOSION", Self::Explosion),
        ("CRUSH", Self::Crush),
        ("ARMOR_PIERCING", Self::ArmorPiercing),
        ("SMALL_ARMS", Self::SmallArms),
        ("GATTLING", Self::Gattling),
        ("RADIATION", Self::Radiation),
        ("FLAME", Self::Flame),
        ("LASER", Self::Laser),
        ("SNIPER", Self::Sniper),
        ("POISON", Self::Poison),
        ("HEALING", Self::Healing),
        ("UNRESISTABLE", Self::Unresistable),
        ("WATER", Self::Water),
        ("DEPLOY", Self::Deploy),
        ("SURRENDER", Self::Surrender),
        ("HACK", Self::Hack),
        ("KILLPILOT", Self::KillPilot),
        ("PENALTY", Self::Penalty),
        ("FALLING", Self::Falling),
        ("MELEE", Self::Melee),
        ("DISARM", Self::Disarm),
        ("HAZARD_CLEANUP", Self::HazardCleanup),
        ("PARTICLE_BEAM", Self::ParticleBeam),
        ("TOPPLING", Self::Toppling),
        ("INFANTRY_MISSILE", Self::InfantryMissile),
        ("AURORA_BOMB", Self::AuroraBomb),
        ("LAND_MINE", Self::LandMine),
        ("JET_MISSILES", Self::JetMissiles),
        ("STEALTHJET_MISSILES", Self::StealthjetMissiles),
        ("MOLOTOV_COCKTAIL", Self::MolotovCocktail),
    ];
}

impl DamageType {
    /// Returns the coefficient slot for this damage class.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Death class (`DeathType` in `Damage.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum DeathType {
    /// Ordinary death.
    #[default]
    Normal = 0,
    /// The special "cannot normally die this way" case.
    None = 1,
    /// Crushed.
    Crushed = 2,
    /// Burned.
    Burned = 3,
    /// Exploded.
    Exploded = 4,
    /// Poisoned.
    Poisoned = 5,
    /// Toppled.
    Toppled = 6,
    /// Flooded.
    Flooded = 7,
    /// Suicided.
    Suicided = 8,
    /// Lasered.
    Lasered = 9,
    /// Detonated.
    Detonated = 10,
    /// Splatted by falling damage.
    Splatted = 11,
    /// Poisoned with the alternate effect.
    PoisonedBeta = 12,
    /// Reserved slot 2.
    Extra2 = 13,
    /// Reserved slot 3.
    Extra3 = 14,
    /// Reserved slot 4.
    Extra4 = 15,
    /// Reserved slot 5.
    Extra5 = 16,
    /// Reserved slot 6.
    Extra6 = 17,
    /// Reserved slot 7.
    Extra7 = 18,
}

impl IniEnum for DeathType {
    const KIND: &'static str = "death type";

    const NAMES: &'static [(&'static str, Self)] = &[
        ("NORMAL", Self::Normal),
        ("NONE", Self::None),
        ("CRUSHED", Self::Crushed),
        ("BURNED", Self::Burned),
        ("EXPLODED", Self::Exploded),
        ("POISONED", Self::Poisoned),
        ("TOPPLED", Self::Toppled),
        ("FLOODED", Self::Flooded),
        ("SUICIDED", Self::Suicided),
        ("LASERED", Self::Lasered),
        ("DETONATED", Self::Detonated),
        ("SPLATTED", Self::Splatted),
        ("POISONED_BETA", Self::PoisonedBeta),
        ("EXTRA_2", Self::Extra2),
        ("EXTRA_3", Self::Extra3),
        ("EXTRA_4", Self::Extra4),
        ("EXTRA_5", Self::Extra5),
        ("EXTRA_6", Self::Extra6),
        ("EXTRA_7", Self::Extra7),
    ];
}
