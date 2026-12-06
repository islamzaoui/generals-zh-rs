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
