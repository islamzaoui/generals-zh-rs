//! Behavioural tests for the `AudioEvent` INI table.

use sage_ini::block::{IniBlockDef, ParseError, parse_block};

use super::AudioEventInfo;

fn parse<T: IniBlockDef>(source: &str) -> Result<T, ParseError> {
    let document = sage_ini::parse_ini(source, "test.ini").expect("tokenizes");
    assert_eq!(document.blocks.len(), 1, "expected one block");
    parse_block::<T>(&document.blocks[0])
}

#[test]
fn audio_event_converts_percentages_and_pairs() {
    let event = parse::<AudioEventInfo>(
        "AudioEvent TankMoveStart\nFilename = tank_move.wav\nVolume = 80%\nVolumeShift = 10%\nPitchShift = 1 1.2\nDelay = 0.1 0.2\nLimit = 3\nSounds = a.wav b.wav\nMinRange = 20\nMaxRange = 60\nEnd\n",
    )
    .unwrap();
    assert_eq!(event.volume, 0.8);
    assert!((event.volume_shift - 0.1).abs() < 1e-6);
    assert_eq!(event.pitch_shift, [1.0, 1.2]);
    assert_eq!(event.delay, [0.1, 0.2]);
    assert_eq!(event.limit, 3);
    assert_eq!(event.sounds, ["a.wav".to_owned(), "b.wav".to_owned()]);
    assert_eq!(event.max_range, 60.0);

    let defaults = parse::<AudioEventInfo>("AudioEvent X\nEnd\n").unwrap();
    assert_eq!(defaults.volume, 1.0);
    assert_eq!(defaults.low_pass_cutoff, 1.0);
    assert_eq!(defaults.pitch_shift, [1.0, 1.0]);
}

#[test]
fn audio_settings_parses_folders_speakers_and_volumes() {
    use super::{AudioSettings, SpeakerType};

    let settings = parse::<AudioSettings>(
        "AudioSettings\nAudioRoot = Audio\nSoundsFolder = Sounds\nUseDigital = yes\nOutputRate = 44100\n\
         Default2DSpeakerType = Headphones\nDefault3DSpeakerType = 7.1 Surround\n\
         MinSampleVolume = 5%\nRelative2DVolume = -20%\nDefaultMoneyTransactionVolume = 50%\n\
         TimeToFadeAudio = 2\nAudioFootprintInBytes = 4096\nEnd\n",
    )
    .unwrap();
    assert_eq!(settings.audio_root, "Audio");
    assert_eq!(settings.sounds_folder, "Sounds");
    assert!(settings.use_digital);
    assert_eq!(settings.output_rate, 44100);
    assert_eq!(settings.default_speaker_type_2d, SpeakerType::Headphones);
    assert_eq!(
        settings.default_speaker_type_3d,
        SpeakerType::SevenOneSurround
    );
    assert!((settings.min_sample_volume - 0.05).abs() < 1e-6);
    assert!((settings.relative_2d_volume + 0.2).abs() < 1e-6);
    assert!((settings.default_money_transaction_volume - 0.5).abs() < 1e-6);
    assert_eq!(settings.max_cache_size, 4096);

    let defaults = parse::<AudioSettings>("AudioSettings\nEnd\n").unwrap();
    assert_eq!(defaults.default_speaker_type_2d, SpeakerType::TwoSpeakers);
    assert!(defaults.use_3d_range_fade);
    assert_eq!(defaults.range_fade_exponent, 4.0);
    assert_eq!(defaults.default_sound_volume, 1.0);
    assert_eq!(defaults.default_money_transaction_volume, 0.0);

    assert!(parse::<AudioSettings>("AudioSettings\nDefault2DSpeakerType = Quad\nEnd\n").is_err());
}

#[test]
fn misc_audio_keeps_event_names_verbatim() {
    use super::MiscAudio;

    let misc = parse::<MiscAudio>(
        "MiscAudio\nGUIClickSound = GUIClick\nCrateMoney = CrateMoneySnd\nUnitPromoted = Promote\nEnd\n",
    )
    .unwrap();
    assert_eq!(misc.gui_click, "GUIClick");
    assert_eq!(misc.crate_money, "CrateMoneySnd");
    assert_eq!(misc.unit_promoted, "Promote");
    assert_eq!(misc.all_cheer, "");
}
