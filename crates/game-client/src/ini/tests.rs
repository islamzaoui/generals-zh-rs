//! Behavioural tests for the client-owned INI tables (`Mouse`, `Weather`, `CommandMap`).

use sage_ini::block::{IniBlockDef, ParseError, parse_block, parse_document};

use super::{CommandMapEntry, DrawGroupInfo, DrawOffset, MouseCursor, WeatherSetting};

fn parse<T: IniBlockDef>(source: &str) -> Result<T, ParseError> {
    let document = sage_ini::parse_ini(source, "test.ini").expect("tokenizes");
    assert_eq!(document.blocks.len(), 1, "expected one block");
    parse_block::<T>(&document.blocks[0])
}

#[test]
fn mouse_cursor_parses_hot_spots_and_defaults() {
    let defaults = parse::<MouseCursor>("Mouse Default\nEnd\n").unwrap();
    assert!(defaults.loop_animation);
    assert_eq!(defaults.frames, 1);
    assert_eq!(defaults.hot_spot, [16, 16]);
    assert_eq!(defaults.fps, 20.0);
    assert_eq!(defaults.directions, 1);
    assert_eq!(defaults.w3d_scale, 1.0);

    let cursor = parse::<MouseCursor>(
        "Mouse Attack\nCursorText = ATTACK\nHotSpot = X:7 Y:9\nFrames = 12\nFPS = 30\nImage = cursors/attack.tga\nEnd\n",
    )
    .unwrap();
    assert_eq!(cursor.cursor_text, "ATTACK");
    assert_eq!(cursor.hot_spot, [7, 9]);
    assert_eq!(cursor.frames, 12);
    assert_eq!(cursor.fps, 30.0);
}

#[test]
fn weather_reads_the_snow_settings() {
    let document = sage_ini::parse_ini(
        "Weather\nSnowTexture = snowflake.tga\nSnowFrequencyScaleX = 0.02\nSnowFrequencyScaleY = 0.05\nSnowAmplitude = 2\nSnowPointSize = 3\nSnowMaxPointSize = 5\nSnowMinPointSize = 1\nSnowQuadSize = 6\nSnowBoxDimensions = 400\nSnowBoxDensity = 5000\nSnowVelocity = 12\nSnowPointSprites = Yes\nSnowEnabled = Yes\nEnd\n",
        "GameData.ini",
    )
    .expect("tokenizes");
    let weather = parse_block::<WeatherSetting>(&document.blocks[0]).expect("parses");
    assert_eq!(weather.snow_texture, "snowflake.tga");
    assert_eq!(weather.snow_frequency_scale_x, 0.02);
    assert_eq!(weather.snow_frequency_scale_y, 0.05);
    assert_eq!(weather.snow_amplitude, 2.0);
    assert_eq!(weather.snow_point_size, 3.0);
    assert_eq!(weather.snow_max_point_size, 5.0);
    assert_eq!(weather.snow_min_point_size, 1.0);
    assert_eq!(weather.snow_quad_size, 6.0);
    assert_eq!(weather.snow_box_dimensions, 400.0);
    assert_eq!(weather.snow_box_density, 5000.0);
    assert_eq!(weather.snow_velocity, 12.0);
    assert!(weather.snow_point_sprites);
    assert!(weather.snow_enabled);
}

#[test]
fn weather_defaults_disable_snow_and_report_unknown_fields() {
    let document = sage_ini::parse_ini("Weather\nEnd\n", "GameData.ini").expect("tokenizes");
    let weather = parse_block::<WeatherSetting>(&document.blocks[0]).unwrap();
    assert!(!weather.snow_enabled);
    assert!(!weather.snow_point_sprites);
    assert_eq!(weather.snow_texture, "");

    let document = sage_ini::parse_ini("Weather\nSnowColour = white\nEnd\n", "GameData.ini")
        .expect("tokenizes");
    assert!(matches!(
        parse_block::<WeatherSetting>(&document.blocks[0]),
        Err(ParseError::UnknownField { .. })
    ));
}

#[test]
fn command_map_reads_the_meta_map_binding() {
    let document = sage_ini::parse_ini(
        "CommandMap MSG_META_SELECT_ALL\nKey = Ctrl\nTransition = DOWN\nModifiers = CTRL\nUseableIn = SAME_TEAM\nDescription = GUI:SelectAll\nDisplayName = GUI:SelectAllName\nEnd\n",
        "CommandMap.ini",
    )
    .expect("tokenizes");
    let entries = parse_document::<CommandMapEntry>(&document).expect("parses");
    assert_eq!(entries.len(), 1);
    let entry = &entries[0];
    assert_eq!(entry.name.as_deref(), Some("MSG_META_SELECT_ALL"));
    assert_eq!(entry.value.keys, ["Ctrl".to_owned()]);
    assert_eq!(entry.value.transition, "DOWN");
    assert_eq!(entry.value.modifiers, ["CTRL".to_owned()]);
    assert_eq!(entry.value.usable_in, ["SAME_TEAM".to_owned()]);
    assert_eq!(entry.value.display_name, "GUI:SelectAllName");

    let defaults = CommandMapEntry::default();
    assert_eq!(defaults.keys, Vec::<String>::new());
    assert_eq!(defaults.transition, "");
}

#[test]
fn draw_group_info_reads_label_styling_and_offsets() {
    let document = sage_ini::parse_ini(
        "DrawGroupInfo\nUsePlayerColor = No\nColorForText = R:10 G:20 B:30\nColorForTextDropShadow = R:1 G:2 B:3 A:4\nFontName = \"Times\"\nFontSize = 12\nFontIsBold = Yes\nDropShadowOffsetX = 2\nDropShadowOffsetY = 3\nDrawPositionXPixel = 7\nDrawPositionYPercent = -25%\nEnd\n",
        "GameData.ini",
    )
    .expect("tokenizes");
    let info = parse_block::<DrawGroupInfo>(&document.blocks[0]).expect("parses");
    assert!(!info.use_player_color);
    assert_eq!(info.color_for_text, [10, 20, 30, 255]);
    assert_eq!(info.color_for_text_drop_shadow, [1, 2, 3, 4]);
    assert_eq!(info.font_name, "Times");
    assert_eq!(info.font_size, 12);
    assert!(info.font_is_bold);
    assert_eq!(info.drop_shadow_offset_x, 2);
    assert_eq!(info.drop_shadow_offset_y, 3);
    assert_eq!(info.draw_position_x, DrawOffset::Pixel(7));
    assert_eq!(info.draw_position_y, DrawOffset::Percent(-0.25));
}

#[test]
fn draw_group_info_defaults_match_upstream_constructor() {
    let info = DrawGroupInfo::default();
    assert_eq!(info.font_name, "Arial");
    assert_eq!(info.font_size, 10);
    assert!(info.use_player_color);
    assert_eq!(info.color_for_text, [255, 255, 255, 255]);
    assert_eq!(info.color_for_text_drop_shadow, [0, 0, 0, 255]);
    assert_eq!(info.draw_position_x, DrawOffset::Percent(-0.05));
    assert_eq!(info.draw_position_y, DrawOffset::Pixel(-10));

    let document = sage_ini::parse_ini("DrawGroupInfo\nFontColour = red\nEnd\n", "GameData.ini")
        .expect("tokenizes");
    assert!(matches!(
        parse_block::<DrawGroupInfo>(&document.blocks[0]),
        Err(ParseError::UnknownField { .. })
    ));
}
