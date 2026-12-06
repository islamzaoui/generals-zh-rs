//! `Armor` blocks from `Armor.ini`.
//!
//! Ported from: `GeneralsMD/Code/GameEngine/Source/GameLogic/Object/Armor.cpp`
//! (`ArmorStore::parseArmorDefinition`, `ArmorTemplate::parseArmorCoefficients`) and
//! `GeneralsMD/Code/GameEngine/Include/GameLogic/Armor.h`.

use crate::ini::block::{FieldSpec, IniBlockDef};
use crate::ini::enums::{DAMAGE_TYPE_COUNT, DamageType, IniEnum};
use crate::ini::value::{FieldError, parse_percent};

/// Damage multiplier set for one armor type.
///
/// Upstream keys the coefficients by [`DamageType`] and starts every slot at `1.0`
/// (`ArmorTemplate::clear`), so a block only overrides the classes it names.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmorTemplate {
    /// Coefficient per damage class; `1.0` means unmodified damage.
    pub coefficients: [f32; DAMAGE_TYPE_COUNT],
}

impl Default for ArmorTemplate {
    fn default() -> Self {
        Self {
            coefficients: [1.0; DAMAGE_TYPE_COUNT],
        }
    }
}

impl ArmorTemplate {
    /// Returns the coefficient for one damage class.
    #[must_use]
    pub fn coefficient(&self, damage_type: DamageType) -> f32 {
        self.coefficients
            .get(damage_type.index())
            .copied()
            .unwrap_or(1.0)
    }
}

impl IniBlockDef for ArmorTemplate {
    const BLOCK: &'static str = "Armor";

    const FIELDS: &'static [FieldSpec<Self>] = &[FieldSpec {
        name: "Armor",
        set: set_armor_coefficient,
    }];
}

/// Applies one `Armor = <damageType> <percent>` row.
///
/// `DEFAULT` writes every class at once, exactly like the upstream callback.
fn set_armor_coefficient(target: &mut ArmorTemplate, values: &[String]) -> Result<(), FieldError> {
    match values {
        [name, percent] => {
            let coefficient = parse_percent(std::slice::from_ref(percent))?;
            if name.eq_ignore_ascii_case("default") {
                target.coefficients = [coefficient; DAMAGE_TYPE_COUNT];
                return Ok(());
            }
            let damage_type =
                DamageType::from_name(name).ok_or_else(|| FieldError::UnknownName {
                    name: name.clone(),
                    kind: "damage type",
                })?;
            if let Some(slot) = target.coefficients.get_mut(damage_type.index()) {
                *slot = coefficient;
            }
            Ok(())
        }
        other => Err(FieldError::Arity(other.len())),
    }
}
