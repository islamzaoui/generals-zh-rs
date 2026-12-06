//! Typed field tables for the terrain-definition blocks `Terrain`, `Road`, and `Bridge`.
//!
//! Ported from:
//! - `Core/GameEngine/Source/Common/TerrainTypes.cpp` (`TerrainType::m_terrainTypeFieldParseTable`),
//!   block parser `Core/GameEngine/Source/Common/INI/INITerrain.cpp`. `Class` resolves against
//!   `terrainTypeNames`, which mirrors the `TerrainClass` enum in
//!   `Core/GameEngine/Include/Common/TerrainTypes.h`.
//! - `Core/GameEngine/Source/GameClient/Terrain/TerrainRoads.cpp` (`m_terrainRoadFieldParseTable`),
//!   block parser `Core/GameEngine/Source/Common/INI/INITerrainRoad.cpp`.
//! - `Core/GameEngine/Source/GameClient/Terrain/TerrainRoads.cpp` (`m_terrainBridgeFieldParseTable`),
//!   block parser `Core/GameEngine/Source/Common/INI/INITerrainBridge.cpp`. The
//!   `TransitionToOCL` / `TransitionToFX` rows use the typed parser in `body_transition.rs`.

use super::{FieldKind, FieldParse, TransitionTarget};

/// Upstream `terrainTypeNames`, indexed by the `TerrainClass` enum value (`TERRAIN_NONE` is 0).
pub(super) const TERRAIN_CLASS_NAMES: &[&str] = &[
    "NONE",
    "DESERT_1",
    "DESERT_2",
    "DESERT_3",
    "EASTERN_EUROPE_1",
    "EASTERN_EUROPE_2",
    "EASTERN_EUROPE_3",
    "SWISS_1",
    "SWISS_2",
    "SWISS_3",
    "SNOW_1",
    "SNOW_2",
    "SNOW_3",
    // Remove all the terrain types below when the art pass is redone.
    "DIRT",
    "GRASS",
    "TRANSITION",
    "ROCK",
    "SAND",
    "CLIFF",
    "WOOD",
    "BLEND_EDGE",
    // New terrain types (for Samm Ivri).
    "DESERT_LIVE",
    "DESERT_DRY",
    "SAND_ACCENT",
    "BEACH_TROPICAL",
    "BEACH_PARK",
    "MOUNTAIN_RUGGED",
    "GRASS_COBBLESTONE",
    "GRASS_ACCENT",
    "RESIDENTIAL",
    "SNOW_RUGGED",
    "SNOW_FLAT",
    "FIELD",
    "ASPHALT",
    "CONCRETE",
    "CHINA",
    "ROCK_ACCENT",
    "URBAN",
];

macro_rules! row {
    ($kind:ident, $token:literal) => {
        FieldParse {
            token: $token,
            kind: FieldKind::$kind,
        }
    };
}

pub(super) const TERRAIN_FIELDS: &[FieldParse] = &[
    row!(Text, "Texture"),
    row!(Bool, "BlendEdges"),
    row!(Bool, "RestrictConstruction"),
    FieldParse {
        token: "Class",
        kind: FieldKind::IndexList(TERRAIN_CLASS_NAMES),
    },
];

pub(super) const ROAD_FIELDS: &[FieldParse] = &[
    row!(Text, "Texture"),
    row!(Real, "RoadWidth"),
    row!(Real, "RoadWidthInTexture"),
];

pub(super) const BRIDGE_FIELDS: &[FieldParse] = &[
    row!(Real, "BridgeScale"),
    row!(Real, "TransitionEffectsHeight"),
    row!(Int, "NumFXPerType"),
    row!(Rgb, "RadarColor"),
    row!(Text, "ScaffoldObjectName"),
    row!(Text, "ScaffoldSupportObjectName"),
    row!(Text, "BridgeModelName"),
    row!(Text, "Texture"),
    row!(Text, "BridgeModelNameDamaged"),
    row!(Text, "TextureDamaged"),
    row!(Text, "BridgeModelNameReallyDamaged"),
    row!(Text, "TextureReallyDamaged"),
    row!(Text, "BridgeModelNameBroken"),
    row!(Text, "TextureBroken"),
    row!(Text, "TowerObjectNameFromLeft"),
    row!(Text, "TowerObjectNameFromRight"),
    row!(Text, "TowerObjectNameToLeft"),
    row!(Text, "TowerObjectNameToRight"),
    row!(Text, "DamagedToSound"),
    row!(Text, "RepairedToSound"),
    FieldParse {
        token: "TransitionToOCL",
        kind: FieldKind::Transition(TransitionTarget::ObjectCreationList),
    },
    FieldParse {
        token: "TransitionToFX",
        kind: FieldKind::Transition(TransitionTarget::FxList),
    },
];

#[cfg(test)]
mod tests {
    use crate::schema::{BodyDamageState, BodyTransition, TransitionKind, TransitionTarget};
    use crate::{IniValue, SchemaRegistry, parse_ini};

    #[test]
    fn terrain_road_and_bridge_blocks_parse_through_typed_tables() {
        let source = "Terrain GrassA\n\
Texture = grass.tga\n\
BlendEdges = Yes\n\
Class = SNOW_1\n\
End\n\
Road Main\n\
Texture = road.tga\n\
RoadWidth = 12.5\n\
RoadWidthInTexture = 0.5\n\
End\n\
Bridge Span\n\
RadarColor = R:255 G:0 B:0\n\
NumFXPerType = 3\n\
TransitionToOCL = Transition:Damage ToState:REALLYDAMAGED EffectNum:1 OCL:OCL_X\n\
End\n";
        let document = parse_ini(source, "Terrain.ini").unwrap();
        let parsed = SchemaRegistry::default().parse_document(&document).unwrap();

        assert_eq!(parsed[0].kind, "Terrain");
        assert_eq!(
            parsed[0].fields[0].value,
            IniValue::Text("grass.tga".to_owned())
        );
        assert_eq!(parsed[0].fields[1].value, IniValue::Boolean(true));
        assert_eq!(parsed[0].fields[2].value, IniValue::Index(10));
        assert_eq!(parsed[1].kind, "Road");
        assert_eq!(parsed[1].fields[1].value, IniValue::Real(12.5));
        assert_eq!(parsed[2].kind, "Bridge");
        assert_eq!(parsed[2].fields[0].value, IniValue::Rgb([255, 0, 0]));
        assert_eq!(parsed[2].fields[1].value, IniValue::Signed(3));
        assert_eq!(
            parsed[2].fields[2].value,
            IniValue::Transition(BodyTransition {
                kind: TransitionKind::Damage,
                to_state: BodyDamageState::ReallyDamaged,
                effect_index: 0,
                target: TransitionTarget::ObjectCreationList,
                name: "OCL_X".to_owned(),
            })
        );
    }

    #[test]
    fn class_rejects_names_outside_the_upstream_table() {
        let document = parse_ini("Terrain Bad\nClass = SNOW\nEnd\n", "Terrain.ini").unwrap();
        assert!(SchemaRegistry::default().parse_document(&document).is_err());
    }

    #[test]
    fn bridge_transition_rows_check_effect_range_and_keyword_order() {
        let effect_four = parse_ini(
            "Bridge B\nTransitionToFX = Transition:Repair ToState:DAMAGED EffectNum:4 FX:FX_Y\nEnd\n",
            "Terrain.ini",
        )
        .unwrap();
        assert!(
            SchemaRegistry::default()
                .parse_document(&effect_four)
                .is_err()
        );

        let out_of_order = parse_ini(
            "Bridge B\nTransitionToFX = ToState:DAMAGED Transition:Repair EffectNum:2 FX:FX_Y\nEnd\n",
            "Terrain.ini",
        )
        .unwrap();
        assert!(
            SchemaRegistry::default()
                .parse_document(&out_of_order)
                .is_err()
        );
    }
}
