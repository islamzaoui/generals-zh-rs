//! Typed field tables for the terrain-definition blocks `Terrain`, `Road`, and `Bridge`.
//!
//! Ported from:
//! - `Core/GameEngine/Source/Common/TerrainTypes.cpp` (`TerrainType::m_terrainTypeFieldParseTable`),
//!   block parser `Core/GameEngine/Source/Common/INI/INITerrain.cpp`.
//! - `Core/GameEngine/Source/GameClient/Terrain/TerrainRoads.cpp` (`m_terrainRoadFieldParseTable`),
//!   block parser `Core/GameEngine/Source/Common/INI/INITerrainRoad.cpp`.
//! - `Core/GameEngine/Source/GameClient/Terrain/TerrainRoads.cpp` (`m_terrainBridgeFieldParseTable`),
//!   block parser `Core/GameEngine/Source/Common/INI/INITerrainBridge.cpp`.
//!
//! `Class` is an index list resolved against upstream `terrainTypeNames`; the names are retained as
//! tokens until the symbolic lookup is ported. `TransitionToOCL` and `TransitionToFX` use custom
//! upstream parsers (`parseTransitionToOCL`, `parseTransitionToFX`) and are retained as raw tokens.

use super::{FieldKind, FieldParse};

macro_rules! terrain_fields {
    ($($kind:ident: $($token:literal),+ $(,)?);+ $(;)?) => {
        &[
            $($(
                FieldParse {
                    token: $token,
                    kind: FieldKind::$kind,
                },
            )+)+
        ]
    };
}

pub(super) const TERRAIN_FIELDS: &[FieldParse] = terrain_fields! {
    Text: "Texture";
    Bool: "BlendEdges", "RestrictConstruction";
    List: "Class";
};

pub(super) const ROAD_FIELDS: &[FieldParse] = terrain_fields! {
    Text: "Texture";
    Real: "RoadWidth", "RoadWidthInTexture";
};

pub(super) const BRIDGE_FIELDS: &[FieldParse] = terrain_fields! {
    Real: "BridgeScale", "TransitionEffectsHeight";
    Int: "NumFXPerType";
    Rgb: "RadarColor";
    Text:
        "ScaffoldObjectName",
        "ScaffoldSupportObjectName",
        "BridgeModelName",
        "Texture",
        "BridgeModelNameDamaged",
        "TextureDamaged",
        "BridgeModelNameReallyDamaged",
        "TextureReallyDamaged",
        "BridgeModelNameBroken",
        "TextureBroken",
        "TowerObjectNameFromLeft",
        "TowerObjectNameFromRight",
        "TowerObjectNameToLeft",
        "TowerObjectNameToRight",
        "DamagedToSound",
        "RepairedToSound";
    Tokens: "TransitionToOCL", "TransitionToFX";
};

#[cfg(test)]
mod tests {
    use crate::{IniValue, SchemaRegistry, parse_ini};

    #[test]
    fn terrain_road_and_bridge_blocks_parse_through_typed_tables() {
        let source = "Terrain GrassA\n\
Texture = grass.tga\n\
BlendEdges = Yes\n\
Class = SNOW\n\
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
        assert_eq!(parsed[1].kind, "Road");
        assert_eq!(parsed[1].fields[1].value, IniValue::Real(12.5));
        assert_eq!(parsed[2].kind, "Bridge");
        assert_eq!(parsed[2].fields[0].value, IniValue::Rgb([255, 0, 0]));
        assert_eq!(parsed[2].fields[1].value, IniValue::Signed(3));
    }
}
