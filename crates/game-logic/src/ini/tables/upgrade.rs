//! `Upgrade` blocks from `Upgrade.ini`.
//!
//! Ported from: `GeneralsMD/Code/GameEngine/Source/Common/System/Upgrade.cpp`
//! (`UpgradeTemplate::m_upgradeFieldParseTable`, `UpgradeCenter::parseUpgradeDefinition`).

crate::ini_block! {
    /// One researchable upgrade definition.
    pub struct UpgradeTemplate : "Upgrade" {
        /// Localized display label (`DisplayName`).
        "DisplayName" => display_name: String, text = String::new();
        /// Upgrade family, an `UpgradeType` index (`TheUpgradeTypeNames`).
        ///
        /// The upstream name table lives in `Upgrade.h`; the symbolic value is kept as text until
        /// the upgrade center lands with Phase 4.4.
        "Type" => upgrade_type: String, text = String::new();
        /// Research time in seconds (`BuildTime`, a `Real`).
        "BuildTime" => build_time: f32, decimal(0.0, 3600.0) = 0.0;
        /// Research cost.
        "BuildCost" => build_cost: i32, integer(0, 100_000) = 0;
        /// Button image name.
        "ButtonImage" => button_image: String, text = String::new();
        /// Sound played while researching.
        "ResearchSound" => research_sound: String, text = String::new();
        /// Sound played when this upgrade becomes available for a unit.
        "UnitSpecificSound" => unit_specific_sound: String, text = String::new();
        /// Academy classification, an `AcademyClassificationType` index.
        "AcademyClassify" => academy_classification: String, text = String::new();
    }
}
