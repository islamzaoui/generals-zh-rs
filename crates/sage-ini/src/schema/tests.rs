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
