//! `PlayerTemplate` blocks from `PlayerTemplate.ini`.
//!
//! Ported from: GeneralsMD/Code/GameEngine/Source/Common/RTS/PlayerTemplate.cpp
//! (`PlayerTemplate::getFieldParse`, `PlayerTemplate::PlayerTemplate`,
//! `PlayerTemplateStore::parsePlayerTemplateDefinition`) and
//! GeneralsMD/Code/GameEngine/Include/Common/PlayerTemplate.h.
//!
//! This first logic slice types the fields needed to identify a player's side, observer status,
//! and the UI assets used by the client. Every block also retains its raw INI entries and reports
//! fields that are not yet ported, so parsing real retail definitions never discards data.

use sage_ini::{IniBlock, IniDocument};

use crate::ini::block::{IniBlockDef, ParseError, UnknownField, parse_block_lenient};

crate::ini_block! {
    /// Typed subset of one upstream player/faction template.
    ///
    /// The source block is retained separately by `PlayerTemplateRecord`, including every field
    /// not yet represented here.
    pub struct PlayerTemplateDefinition : "PlayerTemplate" {
        /// Runtime player side (`PlayerTemplate::getSide`).
        "Side" => side: String, text = String::new();
        /// Base faction side (`PlayerTemplate::getBaseSide`).
        "BaseSide" => base_side: String, text = String::new();
        /// Whether this template is a selectable playable faction.
        "PlayableSide" => playable_side: bool, boolean = false;
        /// Localized faction display label.
        "DisplayName" => display_name: String, text = String::new();
        /// Starting building template name.
        "StartingBuilding" => starting_building: String, text = String::new();
        /// Starting unit 0, retained as an authored template name.
        "StartingUnit0" => starting_unit_0: String, text = String::new();
        /// Starting unit 1, retained as an authored template name.
        "StartingUnit1" => starting_unit_1: String, text = String::new();
        /// Starting unit 2, retained as an authored template name.
        "StartingUnit2" => starting_unit_2: String, text = String::new();
        /// Starting unit 3, retained as an authored template name.
        "StartingUnit3" => starting_unit_3: String, text = String::new();
        /// Starting unit 4, retained as an authored template name.
        "StartingUnit4" => starting_unit_4: String, text = String::new();
        /// Starting unit 5, retained as an authored template name.
        "StartingUnit5" => starting_unit_5: String, text = String::new();
        /// Starting unit 6, retained as an authored template name.
        "StartingUnit6" => starting_unit_6: String, text = String::new();
        /// Starting unit 7, retained as an authored template name.
        "StartingUnit7" => starting_unit_7: String, text = String::new();
        /// Starting unit 8, retained as an authored template name.
        "StartingUnit8" => starting_unit_8: String, text = String::new();
        /// Starting unit 9, retained as an authored template name.
        "StartingUnit9" => starting_unit_9: String, text = String::new();
        /// Intrinsic science names granted when the player is initialized.
        "IntrinsicSciences" => intrinsic_sciences: Vec<String>, names = Vec::new();
        /// Command set used for science purchase at rank 1.
        "PurchaseScienceCommandSetRank1" => purchase_science_command_set_rank_1: String, text = String::new();
        /// Command set used for science purchase at rank 3.
        "PurchaseScienceCommandSetRank3" => purchase_science_command_set_rank_3: String, text = String::new();
        /// Command set used for science purchase at rank 8.
        "PurchaseScienceCommandSetRank8" => purchase_science_command_set_rank_8: String, text = String::new();
        /// Command set for special-power shortcut buttons.
        "SpecialPowerShortcutCommandSet" => special_power_shortcut_command_set: String, text = String::new();
        /// WND name hosting special-power shortcut buttons.
        "SpecialPowerShortcutWinName" => special_power_shortcut_window: String, text = String::new();
        /// Number of special-power shortcut buttons.
        "SpecialPowerShortcutButtonCount" => special_power_shortcut_button_count: i32, integer = 0;
        /// Whether the template represents an observer.
        "IsObserver" => observer: bool, boolean = false;
        /// Whether this is one of the old faction definitions.
        "OldFaction" => old_faction: bool, boolean = false;
        /// Intrinsic science purchase points granted to this player.
        "IntrinsicSciencePurchasePoints" => intrinsic_science_purchase_points: i32, integer = 0;
        /// Score-screen mapped image.
        "ScoreScreenImage" => score_screen_image: String, text = String::new();
        /// Load-screen mapped image.
        "LoadScreenImage" => load_screen_image: String, text = String::new();
        /// Music event for the load screen.
        "LoadScreenMusic" => load_screen_music: String, text = String::new();
        /// Music event for the score screen.
        "ScoreScreenMusic" => score_screen_music: String, text = String::new();
        /// Head watermark mapped image.
        "HeadWaterMark" => head_watermark: String, text = String::new();
        /// Flag watermark mapped image.
        "FlagWaterMark" => flag_watermark: String, text = String::new();
        /// Button image used to represent the faction.
        "EnabledImage" => enabled_image: String, text = String::new();
        /// Side icon mapped image.
        "SideIconImage" => side_icon_image: String, text = String::new();
        /// General portrait mapped image.
        "GeneralImage" => general_image: String, text = String::new();
        /// Beacon object template name.
        "BeaconName" => beacon_template: String, text = String::new();
        /// Localized army tooltip label.
        "ArmyTooltip" => army_tooltip: String, text = String::new();
        /// Faction feature description key.
        "Features" => features: String, text = String::new();
        /// Regular medal mapped image.
        "MedallionRegular" => medallion_regular: String, text = String::new();
        /// Highlight medal mapped image.
        "MedallionHilite" => medallion_hilite: String, text = String::new();
        /// Selected medal mapped image.
        "MedallionSelect" => medallion_select: String, text = String::new();
    }
}

/// One named player template with its original INI block and unported-field diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerTemplateRecord {
    /// Name following the `PlayerTemplate` block token.
    pub name: String,
    /// Typed fields currently consumed by game logic and the client.
    pub definition: PlayerTemplateDefinition,
    /// Original block, including fields that do not yet have a typed Rust representation.
    pub raw_block: IniBlock,
    /// Unknown-to-this-port fields, with original file and line diagnostics.
    pub unknown_fields: Vec<UnknownField>,
}

/// Errors while projecting a `PlayerTemplate` INI document into the typed store.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PlayerTemplateError {
    /// A player template block has no name token.
    #[error("PlayerTemplate block at {path}:{line} has no name")]
    MissingName {
        /// Source file containing the block.
        path: String,
        /// 1-based block declaration line.
        line: usize,
    },
    /// A recognized field contained an invalid typed value.
    #[error(transparent)]
    Parse(#[from] ParseError),
}

/// Ordered collection of player templates, matching the upstream `PlayerTemplateStore`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerTemplateStore {
    templates: Vec<PlayerTemplateRecord>,
}

impl PlayerTemplateStore {
    /// Parses all `PlayerTemplate` blocks from a preprocessed INI document.
    ///
    /// Duplicate names update the earlier definition in place, matching
    /// `PlayerTemplateStore::parsePlayerTemplateDefinition`. Unknown fields are retained in the
    /// raw block and separately reported; they do not prevent the known subset from loading.
    ///
    /// # Errors
    ///
    /// Returns an error for a missing block name or a malformed field that this typed subset
    /// recognizes.
    pub fn from_document(document: &IniDocument) -> Result<Self, PlayerTemplateError> {
        let mut store = Self::default();
        for block in document.blocks_of_kind(PlayerTemplateDefinition::BLOCK) {
            let name = block
                .name
                .clone()
                .ok_or_else(|| PlayerTemplateError::MissingName {
                    path: block.source.clone(),
                    line: block.line,
                })?;
            let (definition, unknown_fields) =
                parse_block_lenient::<PlayerTemplateDefinition>(block)?;
            let record = PlayerTemplateRecord {
                name: name.clone(),
                definition,
                raw_block: block.clone(),
                unknown_fields,
            };
            if let Some(existing) = store
                .templates
                .iter_mut()
                .find(|entry| entry.name.eq_ignore_ascii_case(&name))
            {
                *existing = record;
            } else {
                store.templates.push(record);
            }
        }
        Ok(store)
    }

    /// Returns all player templates in first-declaration order.
    #[must_use]
    pub fn templates(&self) -> &[PlayerTemplateRecord] {
        &self.templates
    }

    /// Finds one template by its authored name, case-insensitively.
    #[must_use]
    pub fn find_by_name(&self, name: &str) -> Option<&PlayerTemplateRecord> {
        self.templates
            .iter()
            .find(|entry| entry.name.eq_ignore_ascii_case(name))
    }

    /// Finds a playable player template for a side, case-insensitively.
    ///
    /// Non-playable and observer templates are not returned by this lookup.
    #[must_use]
    pub fn find_playable_side(&self, side: &str) -> Option<&PlayerTemplateRecord> {
        self.templates.iter().find(|entry| {
            entry.definition.playable_side
                && !entry.definition.observer
                && entry.definition.side.eq_ignore_ascii_case(side)
        })
    }

    /// Finds the first observer template.
    #[must_use]
    pub fn observer(&self) -> Option<&PlayerTemplateRecord> {
        self.templates
            .iter()
            .find(|entry| entry.definition.observer)
    }

    /// Finds templates with an exact base-side match, case-insensitively.
    #[must_use]
    pub fn find_by_base_side(&self, base_side: &str) -> Vec<&PlayerTemplateRecord> {
        self.templates
            .iter()
            .filter(|entry| entry.definition.base_side.eq_ignore_ascii_case(base_side))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> PlayerTemplateStore {
        let document = sage_ini::parse_ini(source, "PlayerTemplate.ini").unwrap();
        PlayerTemplateStore::from_document(&document).unwrap()
    }

    #[test]
    fn player_template_defaults_match_the_upstream_constructor() {
        let store = parse("PlayerTemplate FactionAmerica\nEnd\n");
        let record = store.find_by_name("factionamerica").unwrap();
        assert_eq!(record.definition.side, "");
        assert_eq!(record.definition.base_side, "");
        assert!(!record.definition.playable_side);
        assert!(!record.definition.observer);
        assert!(!record.definition.old_faction);
        assert_eq!(record.definition.intrinsic_science_purchase_points, 0);
        assert_eq!(record.definition.special_power_shortcut_button_count, 0);
    }

    #[test]
    fn parses_player_side_observer_and_client_asset_fields() {
        let source = r"
PlayerTemplate FactionAmerica
  Side = America
  BaseSide = America
  PlayableSide = Yes
  DisplayName = GUI:America
  StartingBuilding = AmericaCommandCenter
  IsObserver = No
  SideIconImage = AmericaSideIcon
  GeneralImage = AmericaGeneral
  BeaconName = AmericaBeacon
  IntrinsicSciencePurchasePoints = 5
  IntrinsicSciences = SCIENCE_A SCIENCE_B
End
PlayerTemplate FactionObserver
  Side = Observer
  IsObserver = Yes
End
";
        let store = parse(source);
        let america = store.find_playable_side("america").unwrap();
        assert_eq!(america.name, "FactionAmerica");
        assert_eq!(america.definition.base_side, "America");
        assert_eq!(america.definition.display_name, "GUI:America");
        assert_eq!(america.definition.starting_building, "AmericaCommandCenter");
        assert_eq!(america.definition.side_icon_image, "AmericaSideIcon");
        assert_eq!(america.definition.general_image, "AmericaGeneral");
        assert_eq!(america.definition.beacon_template, "AmericaBeacon");
        assert_eq!(america.definition.intrinsic_science_purchase_points, 5);
        assert_eq!(
            america.definition.intrinsic_sciences,
            ["SCIENCE_A".to_owned(), "SCIENCE_B".to_owned()]
        );
        assert_eq!(
            store.observer().map(|record| record.name.as_str()),
            Some("FactionObserver")
        );
    }

    #[test]
    fn unknown_fields_remain_in_raw_block_and_are_reported_without_loss() {
        let store = parse(
            r"
PlayerTemplate FactionChina
  Side = China
  StartMoney = 5000
  ProductionCostChange = INFANTRY 90%
End
",
        );
        let record = store.find_by_name("FactionChina").unwrap();
        assert_eq!(record.unknown_fields.len(), 2);
        assert_eq!(record.unknown_fields[0].field, "StartMoney");
        assert_eq!(record.unknown_fields[1].field, "ProductionCostChange");
        assert_eq!(record.raw_block.entries.len(), 3);
        assert_eq!(record.raw_block.entries[0].key, "Side");
        assert_eq!(record.raw_block.source, "PlayerTemplate.ini");
    }

    #[test]
    fn duplicate_template_name_updates_the_first_store_entry() {
        let store = parse(
            r"
PlayerTemplate FactionAmerica
  Side = America
  PlayableSide = Yes
End
PlayerTemplate FactionChina
  Side = China
End
PlayerTemplate factionamerica
  Side = AmericaUpdated
  PlayableSide = Yes
End
",
        );
        assert_eq!(store.templates().len(), 2);
        assert_eq!(store.templates()[0].name, "factionamerica");
        assert_eq!(store.templates()[0].definition.side, "AmericaUpdated");
        assert_eq!(store.templates()[1].name, "FactionChina");
    }

    #[test]
    fn malformed_known_fields_fail_with_the_original_location() {
        let document = sage_ini::parse_ini(
            "PlayerTemplate Broken\nPlayableSide = Maybe\nEnd\n",
            "Data/INI/PlayerTemplate.ini",
        )
        .unwrap();
        let error = PlayerTemplateStore::from_document(&document).unwrap_err();
        assert!(matches!(
            error,
            PlayerTemplateError::Parse(ParseError::Field {
                field,
                file,
                line: 2,
                ..
            }) if field == "PlayableSide" && file == "Data/INI/PlayerTemplate.ini"
        ));
    }

    #[test]
    fn missing_template_name_is_reported() {
        let document = sage_ini::parse_ini(
            "PlayerTemplate\nSide = America\nEnd\n",
            "Data/INI/PlayerTemplate.ini",
        )
        .unwrap();
        let error = PlayerTemplateStore::from_document(&document).unwrap_err();
        assert!(matches!(
            error,
            PlayerTemplateError::MissingName {
                path,
                line: 1
            } if path == "Data/INI/PlayerTemplate.ini"
        ));
    }
}
