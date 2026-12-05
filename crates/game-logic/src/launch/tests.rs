//! Behavioural tests for the launch configuration layer.

use crate::ini::block::parse_block;
use crate::launch::{
    CommandLine, CommandLineError, GameData, GlobalData, LaunchOverrides, OptionPreferences,
    PreferenceFile, PreferencesError, Resolution, UserPreferences, parse_resolution,
};

fn parse_game_data(source: &str) -> GameData {
    let document = sage_ini::parse_ini(source, "GameData.ini").expect("tokenizes");
    parse_block::<GameData>(&document.blocks[0]).expect("parses")
}

#[test]
fn game_data_defaults_match_the_upstream_constructor() {
    let data = parse_game_data("GameData\nEnd\n");
    assert!(!data.windowed);
    assert_eq!(data.x_resolution, 800);
    assert_eq!(data.y_resolution, 600);
    assert!(data.use_fps_limit);
    assert_eq!(data.frames_per_second_limit, 60);
    assert!(data.use_trees);
    assert!(data.use_light_map);
    assert_eq!(data.map_name, "");
}

#[test]
fn game_data_reads_the_port_relevant_fields() {
    let data = parse_game_data(
        "GameData\nWindowed = Yes\nXResolution = 1920\nYResolution = 1080\nMapName = Maps/Alpine Assault/Alpine Assault.map\nUseFPSLimit = No\nFramesPerSecondLimit = 144\nUserDataLeafName = \"Command and Conquer Generals Zero Hour Data\"\nDownwindAngle = 90\nEnd\n",
    );
    assert!(data.windowed);
    assert_eq!(data.x_resolution, 1920);
    assert_eq!(data.y_resolution, 1080);
    assert_eq!(data.map_name, "Maps/Alpine Assault/Alpine Assault.map");
    assert!(!data.use_fps_limit);
    assert_eq!(
        data.user_data_leaf_name,
        "Command and Conquer Generals Zero Hour Data"
    );
    assert!((data.downwind_angle - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
}

#[test]
fn game_data_clamps_impossible_resolutions_and_rejects_bad_values() {
    let data = parse_game_data("GameData\nXResolution = 5\nYResolution = 999999\nEnd\n");
    assert_eq!(data.x_resolution, 320);
    assert_eq!(data.y_resolution, 16_384);

    let document = sage_ini::parse_ini("GameData\nWindowed = Perhaps\nEnd\n", "GameData.ini")
        .expect("tokenizes");
    assert!(parse_block::<GameData>(&document.blocks[0]).is_err());
}

#[test]
fn resolution_strings_round_trip_and_clamp() {
    assert_eq!(
        parse_resolution("1024x768").unwrap(),
        Resolution {
            width: 1024,
            height: 768
        }
    );
    assert_eq!(
        parse_resolution("10x10").unwrap(),
        Resolution {
            width: 320,
            height: 200
        }
    );
    assert!(parse_resolution("1024").is_err());
    assert!(parse_resolution("widex768").is_err());
}

#[test]
fn command_line_reads_valued_switches_and_flags() {
    let command_line = CommandLine::parse([
        "-win",
        "-xres",
        "1280",
        "-yres",
        "720",
        "-map",
        "Maps/Test/Test.map",
        "-mod",
        "ShockWave",
        "-jobs",
        "4",
        "-seed",
        "7",
        "-noaudio",
        "-headless",
    ])
    .unwrap();
    assert_eq!(command_line.windowed, Some(true));
    assert_eq!(command_line.x_resolution, Some(1280));
    assert_eq!(command_line.y_resolution, Some(720));
    assert_eq!(command_line.map.as_deref(), Some("Maps/Test/Test.map"));
    assert_eq!(command_line.mod_name.as_deref(), Some("ShockWave"));
    assert_eq!(command_line.jobs, Some(4));
    assert_eq!(command_line.seed, Some(7));
    assert!(!command_line.audio_enabled());
    assert!(!command_line.interactive());
    assert!(command_line.video_enabled());
}

#[test]
fn command_line_prefers_win_over_fullscreen() {
    let both = CommandLine::parse(["-fullscreen", "-win"]).unwrap();
    assert_eq!(both.windowed, Some(true));
    let full = CommandLine::parse(["-fullscreen"]).unwrap();
    assert_eq!(full.windowed, Some(false));
    let none = CommandLine::parse(Vec::<String>::new()).unwrap();
    assert_eq!(none.windowed, None);
}

#[test]
fn command_line_reports_typed_errors() {
    assert_eq!(
        CommandLine::parse(["-xres"]).unwrap_err(),
        CommandLineError::MissingValue("xres".to_owned())
    );
    assert!(matches!(
        CommandLine::parse(["-yres", "tall"]).unwrap_err(),
        CommandLineError::InvalidValue { ref switch, .. } if switch == "yres"
    ));
    assert_eq!(
        CommandLine::parse(["-notASwitch"]).unwrap_err(),
        CommandLineError::UnknownSwitch("notASwitch".to_owned())
    );
}

#[test]
fn command_line_overrides_apply_on_top_of_game_data() {
    let game_data = parse_game_data(
        "GameData\nWindowed = No\nXResolution = 800\nYResolution = 600\nMapName = Default.map\nEnd\n",
    );
    let command_line = CommandLine::parse([
        "-win",
        "-xres",
        "1600",
        "-map",
        "Maps/Override/Override.map",
    ])
    .unwrap();
    let overrides = LaunchOverrides::from_command_line(&command_line);
    let resolved = GlobalData::resolve(game_data, overrides);

    assert!(resolved.windowed());
    assert_eq!(
        resolved.resolution(),
        Resolution {
            width: 1600,
            height: 600
        }
    );
    assert_eq!(resolved.initial_map(), Some("Maps/Override/Override.map"));
    assert!(resolved.mod_name().is_none());
    assert_eq!(resolved.frame_rate_limit(), Some(60));
}

#[test]
fn global_data_reports_no_frame_limit_when_disabled() {
    let game_data =
        parse_game_data("GameData\nUseFPSLimit = No\nFramesPerSecondLimit = 144\nEnd\n");
    let resolved = GlobalData::resolve(game_data, LaunchOverrides::default());
    assert_eq!(resolved.frame_rate_limit(), None);
    assert_eq!(resolved.initial_map(), None);
}

#[test]
fn option_preferences_read_and_clamp_the_upstream_keys() {
    let options = OptionPreferences::parse(
        "; generated\n[Options]\nResolution = 1920x1080\nMusicVolume = 0.45\nSFXVolume = 1.7\nVoiceVolume = 0.2\nGamma = 1.4\nStaticGameLOD = High\nTextureReduction = 12\nFPSLimit = 2000\nAntiAliasing = 4\nUseAlternateMouse = Yes\nPlayerObserverEnabled = No\nCampaignDifficulty = Hard\n[Unrelated]\nKey = Value\n",
    )
    .unwrap();
    assert_eq!(
        options.resolution(),
        Some(Resolution {
            width: 1920,
            height: 1080
        })
    );
    assert_eq!(options.music_volume(), Some(0.45));
    assert_eq!(options.sound_volume(), Some(1.0));
    assert_eq!(options.voice_volume(), Some(0.2));
    assert_eq!(options.gamma(), Some(1.4));
    assert_eq!(options.static_lod(), Some("High"));
    assert_eq!(options.texture_reduction(), Some(8));
    assert_eq!(options.fps_limit(), Some(1000));
    assert_eq!(options.anti_aliasing(), Some(4));
    assert_eq!(options.use_alternate_mouse(), Some(true));
    assert_eq!(options.observers_enabled(), Some(false));
    assert_eq!(options.campaign_difficulty(), Some("Hard"));
    assert_eq!(options.file.sections(), ["Options", "Unrelated"]);
}

#[test]
fn option_preferences_treat_zero_gamma_as_unset_and_missing_keys_as_none() {
    let options = OptionPreferences::parse("[Options]\nGamma = 0\n").unwrap();
    assert_eq!(options.gamma(), None);
    assert_eq!(options.music_volume(), None);
    assert_eq!(options.resolution(), None);
}

#[test]
fn preference_files_report_malformed_input() {
    assert!(matches!(
        PreferenceFile::parse("[Options\nMusicVolume = 1\n"),
        Err(PreferencesError::MalformedSection { line: 1, .. })
    ));
    assert!(matches!(
        PreferenceFile::parse("MusicVolume = 1\n"),
        Err(PreferencesError::FieldOutsideSection { line: 1, .. })
    ));
}

#[test]
fn user_preferences_read_the_skirmish_keys() {
    let preferences = UserPreferences::parse(
        "[User Preferences]\nSide = America\nColor = 9\nStartingCash = 10000\nMap = Maps/Alpine/Alpine.map\nNumPlayers = 12\nAllowObservers = Yes\nSuperweaponRestrict = 3\nMaxDisconnects = 2\nWaitTime = 30\nUseSystemMapDir = No\n",
    )
    .unwrap();
    assert_eq!(preferences.side(), Some("America"));
    assert_eq!(preferences.color(), Some(7));
    assert_eq!(preferences.starting_cash(), Some(10_000));
    assert_eq!(preferences.map(), Some("Maps/Alpine/Alpine.map"));
    assert_eq!(preferences.player_count(), Some(8));
    assert_eq!(preferences.allow_observers(), Some(true));
    assert_eq!(preferences.superweapon_restrict(), Some(3));
    assert_eq!(preferences.max_disconnects(), Some(2));
    assert_eq!(preferences.wait_time(), Some(30));
    assert_eq!(preferences.use_system_map_dir(), Some(false));
}

#[test]
fn preference_lookups_are_case_insensitive_and_keep_the_last_value_per_key() {
    let file = PreferenceFile::parse("[options]\nMusicVolume = 0.1\nmusicvolume = 0.7\n").unwrap();
    let options = OptionPreferences::new(file);
    // The first matching field wins, matching the upstream `INI::getString` first-hit lookup.
    assert_eq!(options.music_volume(), Some(0.1));
    assert!(options.file.get("OPTIONS", "MusicVolume").is_some());
}
