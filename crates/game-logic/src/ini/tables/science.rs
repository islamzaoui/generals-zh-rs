//! `Science` blocks from `Science.ini`.
//!
//! Ported from: `GeneralsMD/Code/GameEngine/Source/Common/RTS/Science.cpp`
//! (`ScienceStore::friend_parseScienceDefinition`, `myFieldParse`).

use crate::ini::block::{FieldSpec, IniBlockDef};

crate::ini_block! {
    /// One purchasable science definition.
    pub struct ScienceInfo : "Science" {
        /// Sciences that must be owned before this one can be bought.
        "PrerequisiteSciences" => prerequisite_sciences: Vec<String>, names = Vec::new();
        /// Science-point cost (`SciencePurchasePointCost`).
        "SciencePurchasePointCost" => science_purchase_point_cost: i32, integer(0, 1000) = 0;
        /// Whether the science can be granted or bought (`IsGrantable`).
        "IsGrantable" => is_grantable: bool, boolean = false;
        /// Localized display label (`INI::parseAndTranslateLabel` keeps the raw label name).
        "DisplayName" => display_name: String, text = String::new();
        /// Localized description label.
        "Description" => description: String, text = String::new();
    }
}

/// Returns the field table for `Science` blocks.
#[must_use]
pub fn fields() -> &'static [FieldSpec<ScienceInfo>] {
    <ScienceInfo as IniBlockDef>::FIELDS
}
