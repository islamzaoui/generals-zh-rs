// Backend decode and pool/fade tests that need no audio device: the decode helpers are
// exercised directly, and everything else runs over the recording mixer.
use super::*;
use crate::mixer::{clip_duration_ms, decode_static};

/// Builds a minimal PCM16 mono WAV in memory.
fn wav_pcm16(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    #[allow(clippy::cast_possible_truncation)]
    let data_len = (samples.len() * 2) as u32;
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes
}

#[test]
fn tiny_wav_decodes_and_reports_its_duration() {
    // 80 samples at 8000 Hz is exactly 10 ms of audio.
    let bytes = wav_pcm16(&[0i16; 80], 8000);
    let data = decode_static(&bytes).expect("valid PCM WAV decodes");
    assert_eq!(data.num_frames(), 80);

    let clip = AudioClip::new("beep.wav", bytes);
    let duration = clip_duration_ms(&clip).expect("duration reported");
    assert!((duration - 10.0).abs() < 0.5, "10 ms expected, got {duration}");
}

#[test]
fn garbage_bytes_fail_decode_and_have_no_duration() {
    assert!(decode_static(b"this is not an audio file").is_err());
    let clip = AudioClip::new("junk.wav", b"this is not an audio file".to_vec());
    assert_eq!(clip_duration_ms(&clip), None);
}

#[test]
fn minimal_mp3_frame_decodes() {
    // One MPEG-1 Layer III frame: 128 kbps, 44.1 kHz, no padding (417 bytes total).
    // The payload is silence-filled; only the header is meaningful.
    let mut bytes = vec![0u8; 417];
    bytes[0] = 0xFF;
    bytes[1] = 0xFB;
    bytes[2] = 0x90;
    bytes[3] = 0x00;
    assert!(decode_static(&bytes).is_ok(), "single MP3 frame should decode");
}

#[test]
fn manager_reports_mounted_clip_length() {
    let mut manager = manager_with(vec![]);
    manager.register_clip(AudioClip::new("beep.wav", wav_pcm16(&[0i16; 160], 8000)));
    assert!((manager.file_length_ms("beep.wav").unwrap() - 20.0).abs() < 0.5);
    assert_eq!(manager.file_length_ms("missing.wav"), None);
}

#[test]
fn sample_pool_cap_preempts_lower_priority_but_blocks_equal_priority() {
    let mut quiet = event("AmbientBird", "bird.wav");
    quiet.priority = AudioPriority::Low;
    let mut loud = event("Explosion", "boom.wav");
    loud.priority = AudioPriority::High;
    let mut peer = event("TankFire", "tank_fire.wav");
    peer.priority = AudioPriority::High;
    let mut manager = manager_with(vec![quiet, loud, peer]);
    manager.set_sample_pool_cap(Some(1));

    let bird = Arc::clone(manager.event("AmbientBird").unwrap());
    manager.play(AudioRequest::new(bird)).unwrap().unwrap();

    let boom = Arc::clone(manager.event("Explosion").unwrap());
    assert!(
        manager.play(AudioRequest::new(boom)).unwrap().is_some(),
        "higher priority pre-empts the bird"
    );
    assert_eq!(manager.count_playing_event("AmbientBird"), 0);

    let fire = Arc::clone(manager.event("TankFire").unwrap());
    assert_eq!(
        manager.play(AudioRequest::new(fire)).unwrap(),
        None,
        "equal priority cannot take the only voice"
    );
    assert_eq!(manager.playing_count(), 1);
}

#[test]
fn fade_reaches_the_mixer_and_unknown_handles_report_false() {
    let mut manager = manager_with(vec![event("TankFire", "tank_fire.wav")]);
    let event = Arc::clone(manager.event("TankFire").unwrap());
    let handle = manager.play(AudioRequest::new(event)).unwrap().unwrap();

    assert!(manager.fade_event_volume(handle, 0.25, 500));
    assert!(manager.mixer().calls.iter().any(|call| matches!(
        call,
        MixerCall::Fade { volume, duration_ms, .. } if (*volume - 0.25).abs() < 1e-6 && *duration_ms == 500
    )));
    assert!(!manager.fade_event_volume(crate::AudioHandle(999), 0.5, 100));
}

#[test]
fn range_fade_exponent_shapes_distance_attenuation() {
    let mut boom = event("Explosion", "boom.wav");
    boom.min_distance = 10.0;
    boom.max_distance = 100.0;
    let mut manager = manager_with(vec![boom]);
    let settings = crate::ini::AudioSettings {
        use_3d_range_fade: true,
        range_fade_exponent: 2.0,
        ..crate::ini::AudioSettings::default()
    };
    manager.apply_audio_settings(&settings);
    manager.set_listener(AudioListener {
        position: [0.0, 0.0, 0.0],
        forward: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
    });

    let event = Arc::clone(manager.event("Explosion").unwrap());
    let handle = manager
        .play(AudioRequest::new(event).at_position([0.0, 55.0, 0.0]))
        .unwrap()
        .unwrap();
    // Halfway through the range: linear would be 0.5, squared falloff gives 0.75.
    assert!((manager.playing_settings(handle).unwrap().0 - 0.75).abs() < 1e-5);
}

#[test]
fn global_events_use_the_audio_settings_ranges() {
    let mut siren = event("Siren", "siren.wav");
    siren.sound_types = SoundTypes::GLOBAL;
    let mut manager = manager_with(vec![siren]);
    let settings = crate::ini::AudioSettings {
        global_min_range: 10,
        global_max_range: 100,
        use_3d_range_fade: false,
        ..crate::ini::AudioSettings::default()
    };
    manager.apply_audio_settings(&settings);
    manager.set_listener(AudioListener {
        position: [0.0, 0.0, 0.0],
        forward: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
    });

    let event = Arc::clone(manager.event("Siren").unwrap());
    let handle = manager
        .play(AudioRequest::new(event).at_position([0.0, 55.0, 0.0]))
        .unwrap()
        .unwrap();
    assert!((manager.playing_settings(handle).unwrap().0 - 0.5).abs() < 1e-5);
}

#[test]
fn low_pass_cutoff_scales_positional_volume_and_reaches_mix_settings() {
    let mut boom = event("Explosion", "boom.wav");
    boom.min_distance = 10.0;
    boom.max_distance = 100.0;
    boom.low_pass_frequency = 0.5;
    let mut manager = manager_with(vec![boom]);
    let event = Arc::clone(manager.event("Explosion").unwrap());

    let handle = manager
        .play(AudioRequest::new(Arc::clone(&event)).at_position([1.0, 0.0, 0.0]))
        .unwrap()
        .unwrap();
    assert!((manager.playing_settings(handle).unwrap().0 - 0.5).abs() < 1e-6, "volume-equivalent fallback");
    match &manager.mixer().calls[0] {
        MixerCall::Play { settings, .. } => assert_eq!(settings.low_pass, 0.5),
        other => panic!("expected play, got {other:?}"),
    }

    let flat = manager
        .play(AudioRequest::new(event).from_owner(5, Affiliation::Local))
        .unwrap()
        .unwrap();
    assert!((manager.playing_settings(flat).unwrap().0 - 1.0).abs() < 1e-6, "non-positional is unfiltered");
}

#[test]
fn finished_handles_leave_the_playing_set_on_update() {
    let mut manager = manager_with(vec![event("TankFire", "tank_fire.wav")]);
    let event = Arc::clone(manager.event("TankFire").unwrap());
    let handle = manager.play(AudioRequest::new(event)).unwrap().unwrap();

    manager.mixer_mut().finish(crate::MixerHandle(1));
    assert!(manager.is_currently_playing(handle), "still listed until the next update");
    manager.update(Duration::from_millis(16));
    assert!(!manager.is_currently_playing(handle));
    assert_eq!(manager.playing_count(), 0);
}

#[test]
fn pcm_chunks_record_on_the_mixer_and_respect_the_mute_gate() {
    let mut manager = manager_with(vec![]);
    let chunk = [0i16; 800];

    let handle = manager
        .play_pcm(&chunk, 8000, 1)
        .unwrap()
        .expect("unmuted PCM starts");
    assert!(matches!(
        &manager.mixer().calls[0],
        MixerCall::PlayPcm { sample_rate: 8000, channels: 1, sample_count: 800, volume, handle: recorded }
            if (*volume - 1.0).abs() < 1e-6 && *recorded == handle
    ));

    // Muted chunks are dropped before they reach the mixer.
    manager.mute(MuteReasons::WINDOW_FOCUS);
    let calls_before = manager.mixer().calls.len();
    assert_eq!(manager.play_pcm(&chunk, 8000, 1).unwrap(), None);
    assert_eq!(manager.mixer().calls.len(), calls_before);
    manager.unmute(MuteReasons::WINDOW_FOCUS);

    // Unusable formats are backend refusals, not silent drops.
    assert!(manager.play_pcm(&[], 8000, 1).is_err(), "empty chunk");
    assert!(manager.play_pcm(&chunk, 0, 1).is_err(), "zero sample rate");
    assert!(manager.play_pcm(&[0i16; 3], 8000, 2).is_err(), "ragged frames");
}

#[test]
fn level_specific_cleanup_removes_only_level_events_and_stops_them() {
    let mut manager = manager_with(vec![event("TankFire", "tank_fire.wav")]);
    manager.register_clip(clip("ambience.wav"));
    manager.register_level_specific_event(event("LevelAmbience", "ambience.wav"));
    assert!(manager.is_level_specific("LevelAmbience"));
    assert!(!manager.is_level_specific("TankFire"));
    assert!(!manager.is_level_specific("Missing"));

    let ambience = Arc::clone(manager.event("LevelAmbience").unwrap());
    let handle = manager.play(AudioRequest::new(ambience)).unwrap().unwrap();
    assert!(manager.is_currently_playing(handle));
    manager.set_audio_event_volume_override("LevelAmbience", 0.5);

    assert_eq!(manager.remove_level_specific_events(), 1);
    assert_eq!(manager.event_count(), 1, "only the level event is gone");
    assert!(!manager.is_level_specific("LevelAmbience"));
    assert_eq!(manager.audio_event_volume_override("LevelAmbience"), None);
    assert!(!manager.is_currently_playing(handle), "live instance stopped");
    assert_eq!(manager.playing_count(), 0);

    let tank = Arc::clone(manager.event("TankFire").unwrap());
    assert!(manager.play(AudioRequest::new(tank)).unwrap().is_some(), "global events survive");
}

#[test]
fn reregistering_without_the_level_flag_clears_it() {
    let mut manager = manager_with(vec![]);
    manager.register_level_specific_event(event("Cue", "cue.wav"));
    assert!(manager.is_level_specific("Cue"));

    manager.register_event(event("Cue", "cue.wav"));
    assert!(!manager.is_level_specific("Cue"));
    assert_eq!(manager.remove_level_specific_events(), 0);
    assert_eq!(manager.event_count(), 1);
}
