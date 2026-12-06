//! Safe FieldParse-style descriptors and built-in INI schemas.
//!
//! Descriptor metadata is derived from the pinned upstream INI block table and `GlobalData` field
//! table. Rust handlers use typed values instead of C++ pointer offsets and function pointers.

use crate::{IniBlock, IniDocument, IniError};
mod body_transition;
mod game_data_fields;
mod schema_values;
mod terrain_fields;

pub use self::body_transition::{
    BODY_DAMAGE_STATE_NAMES, BodyDamageState, BodyTransition, MAX_BRIDGE_BODY_FX, TransitionKind,
    TransitionTarget,
};

use self::game_data_fields::GAME_DATA_FIELDS;
use self::terrain_fields::{BRIDGE_FIELDS, ROAD_FIELDS, TERRAIN_FIELDS};

/// Value produced by a field descriptor.
#[derive(Debug, Clone, PartialEq)]
pub enum IniValue {
    /// Boolean value.
    Boolean(bool),
    /// Signed integer value.
    Signed(i64),
    /// Unsigned integer value.
    Unsigned(u64),
    /// Floating-point scalar.
    Real(f64),
    /// Text value.
    Text(String),
    /// Ordered list of tokens.
    List(Vec<String>),
    /// RGB components in the inclusive 0-255 range.
    Rgb([u8; 3]),
    /// RGBA components in the inclusive 0-255 range.
    Rgba([u8; 4]),
    /// Two-dimensional coordinate.
    Coord2([f64; 2]),
    /// Three-dimensional coordinate.
    Coord3([f64; 3]),
    /// Raw, untyped tokens retained for a domain-specific parser.
    Tokens(Vec<String>),
    /// Position of a symbolic name in its upstream name table (`INI::parseIndexList`).
    Index(usize),
    /// One typed bridge transition row (`TransitionToOCL` / `TransitionToFX`).
    Transition(BodyTransition),
}

/// Conversion kind associated with an INI field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// Yes/No, case-insensitive, matching the original INI scanner.
    Bool,
    /// Signed integer.
    Int,
    /// Unsigned integer.
    UInt,
    /// Unsigned 8-bit integer.
    UInt8,
    /// Floating-point scalar.
    Real,
    /// Floating-point value required to be greater than zero.
    PositiveReal,
    /// Percentage converted to a 0.0-1.0 ratio.
    Percent,
    /// Degree angle converted to radians.
    Angle,
    /// Duration retained in its source units.
    Duration,
    /// Velocity retained in its source units.
    Velocity,
    /// Acceleration retained in its source units.
    Acceleration,
    /// Single text value.
    Text,
    /// Variable-length token list.
    List,
    /// RGB components written as R:n G:n B:n or three positional values.
    Rgb,
    /// RGBA components written as R:n G:n B:n A:n or positional values.
    Rgba,
    /// X/Y coordinate.
    Coord2,
    /// X/Y/Z coordinate.
    Coord3,
    /// Preserve arbitrary values as untyped tokens.
    Tokens,
    /// Single symbolic name resolved to its position in the given upstream name table.
    IndexList(&'static [&'static str]),
    /// Bridge transition row that fills the given table.
    Transition(TransitionTarget),
}

/// One entry in a FieldParse-style descriptor table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldParse {
    /// Exact field token from the INI source.
    pub token: &'static str,
    /// Typed parser for the field value.
    pub kind: FieldKind,
}

/// Descriptor table for one top-level block type.
#[derive(Debug, Clone, Copy)]
pub struct BlockSchema {
    /// Exact top-level block token.
    pub token: &'static str,
    /// Field descriptors for the block.
    pub fields: &'static [FieldParse],
    /// Whether unlisted fields are retained as raw tokens.
    pub allow_unknown_fields: bool,
}

/// One field after descriptor dispatch.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedField {
    /// Field token.
    pub name: String,
    /// Typed field value.
    pub value: IniValue,
    /// 1-based source line.
    pub line: usize,
}

/// One block after FieldParse-style dispatch.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedIniBlock {
    /// Exact block type token.
    pub kind: String,
    /// Optional block name.
    pub name: Option<String>,
    /// Fields in source order.
    pub fields: Vec<ParsedField>,
    /// Source path.
    pub source: String,
    /// 1-based block declaration line.
    pub line: usize,
}

/// Registry of top-level block types and field descriptors.
#[derive(Debug, Clone, Copy)]
pub struct SchemaRegistry {
    block_types: &'static [&'static str],
    schemas: &'static [BlockSchema],
}

impl Default for SchemaRegistry {
    fn default() -> Self {
        Self {
            block_types: BLOCK_TYPES,
            schemas: BLOCK_SCHEMAS,
        }
    }
}

impl SchemaRegistry {
    /// Returns true when the exact token exists in the upstream block parser table.
    #[must_use]
    pub fn is_known_block_type(&self, token: &str) -> bool {
        self.block_types.contains(&token)
    }

    /// Returns the descriptor table for a block type, when one is registered.
    #[must_use]
    pub fn schema(&self, token: &str) -> Option<&'static BlockSchema> {
        self.schemas.iter().find(|schema| schema.token == token)
    }

    /// Parses all document blocks through their descriptor tables.
    ///
    /// Blocks with known top-level parsers but no portable typed table are retained as raw tokens.
    ///
    /// # Errors
    ///
    /// Returns unknown-block, unknown-field, or value-conversion errors.
    pub fn parse_document(&self, document: &IniDocument) -> Result<Vec<ParsedIniBlock>, IniError> {
        document
            .blocks
            .iter()
            .map(|block| self.parse_block(block))
            .collect()
    }

    /// Parses one block through its field descriptors.
    ///
    /// # Errors
    ///
    /// Returns unknown-block, unknown-field, or value-conversion errors.
    pub fn parse_block(&self, block: &IniBlock) -> Result<ParsedIniBlock, IniError> {
        if !self.is_known_block_type(&block.kind) {
            return Err(IniError::UnknownBlockType {
                kind: block.kind.clone(),
                file: block.source.clone(),
                line: block.line,
            });
        }

        let schema = self.schema(&block.kind);
        let mut fields = Vec::with_capacity(block.entries.len());
        for entry in &block.entries {
            let descriptor = schema.and_then(|table| {
                table
                    .fields
                    .iter()
                    .find(|field| field.token == entry.key || field.token == "*")
            });
            let kind = match descriptor {
                Some(field) => field.kind,
                None if schema.is_none_or(|table| table.allow_unknown_fields) => FieldKind::Tokens,
                None => {
                    return Err(IniError::UnknownField {
                        kind: block.kind.clone(),
                        field: entry.key.clone(),
                        file: block.source.clone(),
                        line: entry.line,
                    });
                }
            };
            let value = schema_values::parse_field(kind, &entry.values).map_err(|message| {
                IniError::InvalidFieldValue {
                    kind: block.kind.clone(),
                    field: entry.key.clone(),
                    file: block.source.clone(),
                    line: entry.line,
                    message,
                }
            })?;
            fields.push(ParsedField {
                name: entry.key.clone(),
                value,
                line: entry.line,
            });
        }

        Ok(ParsedIniBlock {
            kind: block.kind.clone(),
            name: block.name.clone(),
            fields,
            source: block.source.clone(),
            line: block.line,
        })
    }
}
macro_rules! field_table {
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

const CONTROL_BAR_SCHEME_FIELDS: &[FieldParse] = field_table! {
    Text: "Side", "GenArrow";
    Coord2: "ScreenCreationRes";
};

const WATER_SET_FIELDS: &[FieldParse] = field_table! {
    Text: "SkyTexture", "WaterTexture";
    Rgba:
        "Vertex00Color",
        "Vertex10Color",
        "Vertex01Color",
        "Vertex11Color",
        "DiffuseColor",
        "TransparentDiffuseColor";
    Real: "UScrollPerMS", "VScrollPerMS", "SkyTexelsPerUnit";
    Int: "WaterRepeatCount";
};

const WATER_TRANSPARENCY_FIELDS: &[FieldParse] = field_table! {
    Real: "TransparentWaterDepth", "TransparentWaterMinOpacity";
    Rgb: "StandingWaterColor", "RadarWaterColor";
    Text:
        "StandingWaterTexture",
        "SkyboxTextureN",
        "SkyboxTextureE",
        "SkyboxTextureS",
        "SkyboxTextureW",
        "SkyboxTextureT";
    Bool: "AdditiveBlending";
};

const RANK_FIELDS: &[FieldParse] = field_table! {
    Text: "RankName";
    Int: "SkillPointsNeeded";
    List: "SciencesGranted";
    UInt: "SciencePurchasePointsGranted";
};

const RAW_FIELDS: &[FieldParse] = &[FieldParse {
    token: "*",
    kind: FieldKind::Tokens,
}];

const BLOCK_TYPES: &[&str] = &[
    "AIData",
    "Animation",
    "Armor",
    "AudioEvent",
    "AudioSettings",
    "BenchProfile",
    "Bridge",
    "Campaign",
    "ChallengeGenerals",
    "CommandButton",
    "CommandMap",
    "CommandSet",
    "ControlBarResizer",
    "ControlBarScheme",
    "CrateData",
    "Credits",
    "DamageFX",
    "DialogEvent",
    "DrawGroupInfo",
    "DynamicGameLOD",
    "EvaEvent",
    "FXList",
    "GameData",
    "HeaderTemplate",
    "InGameUI",
    "LODPreset",
    "Language",
    "Locomotor",
    "MapCache",
    "MapData",
    "MappedImage",
    "MiscAudio",
    "Mouse",
    "MouseCursor",
    "MultiplayerColor",
    "MultiplayerSettings",
    "MultiplayerStartingMoneyChoice",
    "MusicTrack",
    "Object",
    "ObjectCreationList",
    "ObjectReskin",
    "OnlineChatColors",
    "ParticleSystem",
    "PlayerTemplate",
    "Rank",
    "ReallyLowMHz",
    "Road",
    "Science",
    "ScriptAction",
    "ScriptCondition",
    "ShellMenuScheme",
    "SpecialPower",
    "StaticGameLOD",
    "Terrain",
    "Upgrade",
    "Video",
    "WaterSet",
    "WaterTransparency",
    "Weapon",
    "Weather",
    "WindowTransition",
];

const BLOCK_SCHEMAS: &[BlockSchema] = &[
    BlockSchema {
        token: "GameData",
        fields: GAME_DATA_FIELDS,
        allow_unknown_fields: false,
    },
    BlockSchema {
        token: "WaterSet",
        fields: WATER_SET_FIELDS,
        allow_unknown_fields: false,
    },
    BlockSchema {
        token: "WaterTransparency",
        fields: WATER_TRANSPARENCY_FIELDS,
        allow_unknown_fields: false,
    },
    BlockSchema {
        token: "Rank",
        fields: RANK_FIELDS,
        allow_unknown_fields: false,
    },
    BlockSchema {
        token: "Terrain",
        fields: TERRAIN_FIELDS,
        allow_unknown_fields: false,
    },
    BlockSchema {
        token: "Road",
        fields: ROAD_FIELDS,
        allow_unknown_fields: false,
    },
    BlockSchema {
        token: "Bridge",
        fields: BRIDGE_FIELDS,
        allow_unknown_fields: false,
    },
    BlockSchema {
        // The full upstream scheme contains image-part and animation declarations. These three
        // fields drive scheme selection and ControlBarArrow; retain the other fields losslessly.
        token: "ControlBarScheme",
        fields: CONTROL_BAR_SCHEME_FIELDS,
        allow_unknown_fields: true,
    },
    // These top-level parser callbacks are game/domain specific; retain entries losslessly until
    // their full model objects and callback handlers are ported.
    BlockSchema {
        token: "Weather",
        fields: RAW_FIELDS,
        allow_unknown_fields: true,
    },
    BlockSchema {
        token: "CommandMap",
        fields: RAW_FIELDS,
        allow_unknown_fields: true,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_ini;

    #[test]
    fn game_data_registry_contains_upstream_fields_and_converts_values() {
        assert_eq!(GAME_DATA_FIELDS.len(), 382);
        let document = parse_ini(
            "GameData\nWindowed = Yes\nXResolution = 1920\nRefundPercent = 50\nEnd\n",
            "GameData.ini",
        )
        .unwrap();
        let parsed = SchemaRegistry::default().parse_document(&document).unwrap();
        assert_eq!(parsed[0].fields[0].value, IniValue::Boolean(true));
        assert_eq!(parsed[0].fields[1].value, IniValue::Signed(1920));
        assert_eq!(parsed[0].fields[2].value, IniValue::Real(0.5));
    }

    #[test]
    fn water_and_rank_tables_dispatch_typed_values() {
        let document = parse_ini(
            r"WaterSet Morning
SkyTexture = sky.tga
WaterRepeatCount = 4
Vertex00Color = R:1 G:2 B:3 A:255
End
Rank 1
RankName = Rank1
SkillPointsNeeded = 100
SciencesGranted = SCIENCE_A SCIENCE_B
SciencePurchasePointsGranted = 2
End
",
            "Water.ini",
        )
        .unwrap();
        let parsed = SchemaRegistry::default().parse_document(&document).unwrap();
        assert_eq!(parsed[0].fields[1].value, IniValue::Signed(4));
        assert_eq!(parsed[0].fields[2].value, IniValue::Rgba([1, 2, 3, 255]));
        assert_eq!(parsed[1].fields[1].value, IniValue::Signed(100));
        assert_eq!(
            parsed[1].fields[2].value,
            IniValue::List(vec!["SCIENCE_A".to_owned(), "SCIENCE_B".to_owned()])
        );
    }

    #[test]
    fn command_map_and_weather_are_retained_as_raw_fields() {
        let document = parse_ini(
            "CommandMap\nShortcut = KEY_A CTRL\nEnd\nWeather Rain\nIntensity = high steady\nEnd\n",
            "CommandMap.ini",
        )
        .unwrap();
        let parsed = SchemaRegistry::default().parse_document(&document).unwrap();
        assert_eq!(
            parsed[0].fields[0].value,
            IniValue::Tokens(vec!["KEY_A".to_owned(), "CTRL".to_owned()])
        );
        assert_eq!(
            parsed[1].fields[0].value,
            IniValue::Tokens(vec!["high".to_owned(), "steady".to_owned()])
        );
    }

    #[test]
    fn rgba_alpha_is_optional_and_unsigned_bytes_are_range_checked() {
        let valid = parse_ini(
            "GameData\nClearAlpha = 255\nEnd\nWaterSet Morning\nVertex00Color = R:1 G:2 B:3\nEnd\n",
            "GameData.ini",
        )
        .unwrap();
        let parsed = SchemaRegistry::default().parse_document(&valid).unwrap();
        assert_eq!(parsed[0].fields[0].value, IniValue::Unsigned(255));
        assert_eq!(parsed[1].fields[0].value, IniValue::Rgba([1, 2, 3, 255]));

        let invalid = parse_ini("GameData\nClearAlpha = 256\nEnd\n", "GameData.ini").unwrap();
        assert!(matches!(
            SchemaRegistry::default().parse_document(&invalid),
            Err(IniError::InvalidFieldValue { .. })
        ));
    }

    #[test]
    fn strict_game_data_descriptor_rejects_unknown_fields() {
        let document = parse_ini("GameData\nNotARealField = 1\nEnd\n", "GameData.ini").unwrap();
        assert!(matches!(
            SchemaRegistry::default().parse_document(&document),
            Err(IniError::UnknownField { .. })
        ));
    }

    #[test]
    fn block_type_table_matches_the_upstream_registry() {
        let registry = SchemaRegistry::default();
        assert!(registry.is_known_block_type("GameData"));
        assert!(registry.is_known_block_type("Object"));
        assert!(registry.is_known_block_type("Weather"));
        assert!(!registry.is_known_block_type("gamedata"));
        assert_eq!(BLOCK_TYPES.len(), 61);
        assert_eq!(GAME_DATA_FIELDS.len(), 382);
    }
}
