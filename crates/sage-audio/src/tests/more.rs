// Continuation of the sage-audio test suite (split to keep files under 500 lines).
use super::*;

#[test]
fn delayed_requests_start_after_the_delay_elapses() {
    let mut boom = event("Explosion", "boom.wav");
    boom.controls = AudioControls::POST_DELAY;
    boom.delay_min_ms = 100;
    boom.delay_max_ms = 100;
    let mut manager = manager_with(vec![boom]);
    let event = Arc::clone(manager.event("Explosion").unwrap());

    let handle = manager.play(AudioRequest::new(event)).unwrap().unwrap();
    assert_eq!(manager.pending_count(), 1);
    assert!(manager.is_currently_playing(handle));

    manager.update(Duration::from_millis(50));
    assert_eq!(manager.pending_count(), 1);
    assert_eq!(manager.mixer().calls, Vec::<MixerCall>::new());

    manager.update(Duration::from_millis(60));
    assert_eq!(manager.pending_count(), 0);
    assert_eq!(manager.playing_count(), 1);
    assert_eq!(manager.mixer().played_paths(), ["boom.wav"]);
}

#[test]
fn removal_plays_the_decay_sound_and_stops_the_original() {
    let mut tank = event("TankMove", "tank_move.wav");
    tank.decay_sounds = vec!["tank_stop.wav".to_owned()];
    let mut manager = manager_with(vec![tank.clone()]);
    manager.register_clip(clip("tank_stop.wav"));

    let event = Arc::clone(manager.event("TankMove").unwrap());
    let handle = manager.play(AudioRequest::new(event)).unwrap().unwrap();
    manager.remove_event(handle);

    assert_eq!(
        manager.mixer().played_paths(),
        ["tank_move.wav", "tank_stop.wav"]
    );
    assert_eq!(
        manager.count_playing_event("TankMove"),
        1,
        "only the decay remains"
    );
    assert!(!manager.is_currently_playing(handle));
}

#[test]
fn looping_sounds_repeat_until_the_loop_count_is_spent() {
    let mut hum = event("GeneratorHum", "hum.wav");
    hum.controls = AudioControls::LOOP;
    hum.loop_count = 2;
    let mut manager = manager_with(vec![hum]);
    let event = Arc::clone(manager.event("GeneratorHum").unwrap());

    manager.play(AudioRequest::new(event)).unwrap().unwrap();
    assert_eq!(manager.mixer().played_paths().len(), 1);

    let first = manager.mixer().played_paths().len();
    let mixer_handle = crate::MixerHandle(1);
    manager.mixer_mut().finish(mixer_handle);
    manager.update(Duration::from_millis(16));
    assert_eq!(manager.mixer().played_paths().len(), first + 1);

    manager.mixer_mut().finish(crate::MixerHandle(2));
    manager.update(Duration::from_millis(16));
    manager.mixer_mut().finish(crate::MixerHandle(3));
    manager.update(Duration::from_millis(16));
    assert_eq!(manager.playing_count(), 0, "loop count exhausted");
}

#[test]
fn permanent_sounds_never_stop_on_their_own() {
    let mut hum = event("GeneratorHum", "hum.wav");
    hum.controls = AudioControls::LOOP;
    hum.loop_count = 0;
    assert!(hum.is_permanent_sound());

    let mut manager = manager_with(vec![hum]);
    let event = Arc::clone(manager.event("GeneratorHum").unwrap());
    manager.play(AudioRequest::new(event)).unwrap().unwrap();

    for index in 1..4 {
        manager.mixer_mut().finish(crate::MixerHandle(index));
        manager.update(Duration::from_millis(16));
    }
    assert_eq!(manager.playing_count(), 1);
}

#[test]
fn mute_reasons_pause_and_resume_every_sound() {
    let mut manager = manager_with(vec![event("TankFire", "tank_fire.wav")]);
    let event = Arc::clone(manager.event("TankFire").unwrap());
    manager.play(AudioRequest::new(event)).unwrap().unwrap();

    manager.mute(MuteReasons::WINDOW_FOCUS);
    assert!(
        manager
            .mixer()
            .calls
            .iter()
            .any(|call| matches!(call, MixerCall::Pause(_)))
    );

    manager.unmute(MuteReasons::WINDOW_FOCUS);
    assert!(
        manager
            .mixer()
            .calls
            .iter()
            .any(|call| matches!(call, MixerCall::Resume(_)))
    );
    assert!(manager.mute_reasons().is_empty());
}

#[test]
fn stop_audio_targets_only_the_requested_subsystems() {
    let mut music = event("MenuMusic", "menu.mp3");
    music.sound_type = AudioType::Music;
    let mut manager = manager_with(vec![music, event("TankFire", "tank_fire.wav")]);
    let music_event = Arc::clone(manager.event("MenuMusic").unwrap());
    let sound_event = Arc::clone(manager.event("TankFire").unwrap());
    manager
        .play(AudioRequest::new(music_event))
        .unwrap()
        .unwrap();
    manager
        .play(AudioRequest::new(sound_event))
        .unwrap()
        .unwrap();

    manager.stop_audio(AudioAffect::MUSIC);
    assert_eq!(manager.count_playing_event("MenuMusic"), 0);
    assert_eq!(manager.count_playing_event("TankFire"), 1);
}

#[test]
fn music_rotation_wraps_and_records_completions() {
    let mut first = event("TrackOne", "one.mp3");
    first.sound_type = AudioType::Music;
    let mut second = event("TrackTwo", "two.mp3");
    second.sound_type = AudioType::Music;
    let mut manager = manager_with(vec![first, second]);
    manager.add_music_track("TrackOne");
    manager.add_music_track("TrackTwo");

    assert_eq!(manager.next_music_track().as_deref(), Some("TrackOne"));
    assert_eq!(manager.next_music_track().as_deref(), Some("TrackTwo"));
    assert_eq!(manager.next_music_track().as_deref(), Some("TrackOne"));
    assert_eq!(manager.previous_music_track().as_deref(), Some("TrackTwo"));

    let track = Arc::clone(manager.event("TrackTwo").unwrap());
    manager.play(AudioRequest::new(track)).unwrap().unwrap();
    assert!(manager.is_music_playing());
    manager.mixer_mut().finish(crate::MixerHandle(1));
    manager.update(Duration::from_millis(16));
    assert!(!manager.is_music_playing());
    assert!(manager.has_music_track_completed("TrackTwo", 1));
}

#[test]
fn audibility_follows_the_sound_type_flags() {
    let mut allied = event("AllyVoice", "ally.wav");
    allied.sound_types = SoundTypes::VOICE | SoundTypes::ALLIES;
    let mut enemy = event("EnemyVoice", "enemy.wav");
    enemy.sound_types = SoundTypes::VOICE | SoundTypes::ENEMIES;
    let mut shrouded = event("ShroudedSound", "shroud.wav");
    shrouded.sound_types = SoundTypes::WORLD | SoundTypes::SHROUDED;
    let manager = manager_with(vec![allied, enemy, shrouded]);

    let ally = Arc::clone(manager.event("AllyVoice").unwrap());
    assert!(
        manager
            .should_play_locally(&AudioRequest::new(ally.clone()).from_owner(1, Affiliation::Ally))
    );
    assert!(
        !manager.should_play_locally(&AudioRequest::new(ally).from_owner(1, Affiliation::Enemy))
    );

    let foe = Arc::clone(manager.event("EnemyVoice").unwrap());
    assert!(
        manager
            .should_play_locally(&AudioRequest::new(foe.clone()).from_owner(2, Affiliation::Enemy))
    );
    assert!(!manager.should_play_locally(&AudioRequest::new(foe).from_owner(2, Affiliation::Ally)));

    let shrouded_event = Arc::clone(manager.event("ShroudedSound").unwrap());
    assert!(manager.should_play_locally(&AudioRequest::new(shrouded_event.clone())));
    assert!(!manager.should_play_locally(&AudioRequest::new(shrouded_event).shrouded(true)));
}

#[test]
fn speech_can_be_suppressed_globally() {
    let mut voice = event("AllyVoice", "ally.wav");
    voice.sound_types = SoundTypes::VOICE | SoundTypes::PLAYER;
    let mut manager = manager_with(vec![voice]);
    manager.set_disallow_speech(true);
    let event = Arc::clone(manager.event("AllyVoice").unwrap());
    assert_eq!(manager.play(AudioRequest::new(event)).unwrap(), None);
    assert!(!manager.is_object_playing_voice(0));
    manager.set_disallow_speech(false);
}

#[test]
fn time_of_day_selects_the_matching_sound_list() {
    let mut birds = event("Birds", "day.wav");
    birds.sounds_night = vec!["night.wav".to_owned()];
    let mut manager = manager_with(vec![birds]);
    manager.register_clip(clip("night.wav"));
    let event = Arc::clone(manager.event("Birds").unwrap());

    let mut request = AudioRequest::new(event.clone()).from_owner(1, Affiliation::Local);
    request.time_of_day = TimeOfDay::Night;
    manager.play(request).unwrap().unwrap();
    assert_eq!(manager.mixer().played_paths(), ["night.wav"]);

    manager
        .play(AudioRequest::new(event).from_owner(2, Affiliation::Local))
        .unwrap()
        .unwrap();
    assert_eq!(manager.mixer().played_paths(), ["night.wav", "day.wav"]);
}

#[test]
fn decay_and_attack_lists_override_the_default_list() {
    let mut sounds = event("UnitAck", "ack.wav");
    sounds.attack_sounds = vec!["attack.wav".to_owned()];
    sounds.decay_sounds = vec!["decay.wav".to_owned()];
    let mut manager = manager_with(vec![sounds]);
    manager.register_clip(clip("attack.wav"));
    manager.register_clip(clip("decay.wav"));
    let event = Arc::clone(manager.event("UnitAck").unwrap());

    let mut request = AudioRequest::new(event.clone());
    request.which = PlayingWhich::Attack;
    manager.play(request).unwrap().unwrap();

    let mut request = AudioRequest::new(event);
    request.which = PlayingWhich::Decay;
    manager.play(request).unwrap().unwrap();

    assert_eq!(manager.mixer().played_paths(), ["attack.wav", "decay.wav"]);
}

#[test]
fn volume_setters_clamp_and_report() {
    let mut manager = manager_with(vec![]);
    manager.set_volume(VolumeType::Music, 5.0);
    assert_eq!(manager.volume(VolumeType::Music), 1.0);
    manager.set_volume(VolumeType::Speech, -1.0);
    assert_eq!(manager.volume(VolumeType::Speech), 0.0);
    manager.set_script_volume(3.0);
    manager.set_zoom_volume(-0.5);
    assert_eq!(manager.volume(VolumeType::Sound), 1.0);
}

#[test]
fn positional_voice_and_streaming_events_route_to_their_volume_layers() {
    // Distinct layer volumes so the recorded mix volume identifies the route taken.
    let mut boom = event("Explosion", "boom.wav");
    boom.min_distance = 10.0;
    boom.max_distance = 100.0;
    boom.sound_types = SoundTypes::WORLD;
    let mut voice = event("AllyVoice", "ally.wav");
    voice.sound_types = SoundTypes::VOICE | SoundTypes::PLAYER;
    let mut dialog = event("DialogLine", "line.wav");
    dialog.sound_type = AudioType::Streaming;
    let mut plain = event("UiClick", "click.wav");
    plain.sound_types = SoundTypes::UI;
    let mut manager = manager_with(vec![boom, voice, dialog, plain]);
    manager.set_volume(VolumeType::Sound, 0.1);
    manager.set_volume(VolumeType::Sound3D, 0.5);
    manager.set_volume(VolumeType::Speech, 0.9);
    manager.set_volume(VolumeType::Music, 0.3);

    let play = |manager: &mut AudioManager<RecordingMixer>, name: &str, position: Option<[f32; 3]>| {
        let event = Arc::clone(manager.event(name).unwrap());
        let mut request = AudioRequest::new(event);
        if let Some(position) = position {
            request = request.at_position(position);
        }
        let handle = manager.play(request).unwrap().expect("plays");
        manager.playing_settings(handle).unwrap().0
    };

    assert!((play(&mut manager, "Explosion", Some([1.0, 0.0, 0.0])) - 0.5).abs() < 1e-6, "positional uses Sound3D");
    assert!((play(&mut manager, "AllyVoice", None) - 0.9).abs() < 1e-6, "voice uses Speech");
    assert!((play(&mut manager, "DialogLine", None) - 0.9).abs() < 1e-6, "streaming uses Speech");
    assert!((play(&mut manager, "UiClick", None) - 0.1).abs() < 1e-6, "plain effects use Sound");

    // The script layer is per subsystem as well.
    manager.set_script_volume_for(VolumeType::Sound3D, 0.5);
    let event = Arc::clone(manager.event("Explosion").unwrap());
    let handle = manager
        .play(AudioRequest::new(event).at_position([1.0, 0.0, 0.0]).from_owner(9, Affiliation::Local))
        .unwrap()
        .expect("plays");
    assert!((manager.playing_settings(handle).unwrap().0 - 0.25).abs() < 1e-6, "0.5 system * 0.5 script");
}

#[test]
fn play_while_muted_or_paused_records_no_backend_start() {
    let mut manager = manager_with(vec![event("TankFire", "tank_fire.wav")]);
    let event = Arc::clone(manager.event("TankFire").unwrap());

    manager.mute(MuteReasons::WINDOW_FOCUS);
    assert_eq!(
        manager.play(AudioRequest::new(Arc::clone(&event))).unwrap(),
        None,
        "muted requests do not start"
    );
    assert_eq!(manager.mixer().calls, Vec::<MixerCall>::new());

    manager.unmute(MuteReasons::WINDOW_FOCUS);
    manager.pause_all();
    assert_eq!(
        manager.play(AudioRequest::new(Arc::clone(&event))).unwrap(),
        None,
        "paused requests do not start"
    );
    assert_eq!(manager.mixer().calls, Vec::<MixerCall>::new());

    manager.resume_all();
    assert!(manager.play(AudioRequest::new(event)).unwrap().is_some());
    assert_eq!(manager.mixer().played_paths(), ["tank_fire.wav"]);
}

#[test]
fn delayed_requests_wait_out_a_mute_before_starting() {
    let mut boom = event("Explosion", "boom.wav");
    boom.controls = AudioControls::POST_DELAY;
    boom.delay_min_ms = 100;
    boom.delay_max_ms = 100;
    let mut manager = manager_with(vec![boom]);
    let event = Arc::clone(manager.event("Explosion").unwrap());
    manager.play(AudioRequest::new(event)).unwrap().unwrap();

    manager.mute(MuteReasons::WINDOW_FOCUS);
    manager.update(Duration::from_millis(500));
    assert_eq!(manager.pending_count(), 1, "delay does not elapse while muted");
    assert_eq!(manager.mixer().calls, Vec::<MixerCall>::new());

    manager.unmute(MuteReasons::WINDOW_FOCUS);
    manager.update(Duration::from_millis(500));
    assert_eq!(manager.mixer().played_paths(), ["boom.wav"]);
}

#[test]
fn subsystem_switches_gate_only_their_own_layer() {
    let mut music = event("MenuMusic", "menu.mp3");
    music.sound_type = AudioType::Music;
    let mut manager = manager_with(vec![music, event("TankFire", "tank_fire.wav")]);
    let music_event = Arc::clone(manager.event("MenuMusic").unwrap());
    let sound_event = Arc::clone(manager.event("TankFire").unwrap());

    assert!(manager.is_on(AudioAffect::MUSIC));
    manager.set_on(false, AudioAffect::MUSIC);
    assert!(!manager.is_on(AudioAffect::MUSIC));
    assert_eq!(manager.play(AudioRequest::new(music_event.clone())).unwrap(), None);
    assert!(manager.play(AudioRequest::new(sound_event)).unwrap().is_some());

    manager.set_on(true, AudioAffect::MUSIC);
    assert!(manager.is_on(AudioAffect::MUSIC));
    assert!(manager.play(AudioRequest::new(music_event)).unwrap().is_some());
}

#[test]
fn named_volume_overrides_apply_clear_and_disable() {
    let mut manager = manager_with(vec![event("TankFire", "tank_fire.wav")]);
    let event = Arc::clone(manager.event("TankFire").unwrap());

    manager.set_audio_event_volume_override("TankFire", 0.5);
    assert_eq!(manager.audio_event_volume_override("TankFire"), Some(0.5));
    let handle = manager
        .play(AudioRequest::new(Arc::clone(&event)))
        .unwrap()
        .expect("plays at the override");
    assert!((manager.playing_settings(handle).unwrap().0 - 0.5).abs() < 1e-6);

    manager.set_audio_event_volume_override("TankFire", -1.0);
    assert_eq!(manager.audio_event_volume_override("TankFire"), None);
    let second = manager
        .play(AudioRequest::new(Arc::clone(&event)).from_owner(3, Affiliation::Local))
        .unwrap()
        .expect("plays at full volume again");
    assert!((manager.playing_settings(second).unwrap().0 - 1.0).abs() < 1e-6);

    manager.set_audio_event_enabled("TankFire", false);
    assert_eq!(manager.audio_event_volume_override("TankFire"), Some(0.0));
    assert_eq!(
        manager
            .play(AudioRequest::new(event).from_owner(4, Affiliation::Local))
            .unwrap(),
        None,
        "a disabled event does not start"
    );
    assert_eq!(manager.remove_disabled_events(), 2, "both live instances are removed");
    assert_eq!(manager.playing_count(), 0);

    manager.set_audio_event_volume_override("", 0.25);
    assert_eq!(manager.audio_event_volume_override("TankFire"), None, "empty name clears all");
}

#[test]
fn default_selection_cycles_round_robin_starting_at_the_first_sound() {
    let mut cycle = event("Cycle", "a.wav");
    cycle.sounds = vec!["a.wav".to_owned(), "b.wav".to_owned(), "c.wav".to_owned()];
    let mut manager = manager_with(vec![cycle]);
    manager.register_clip(clip("b.wav"));
    manager.register_clip(clip("c.wav"));
    let event = Arc::clone(manager.event("Cycle").unwrap());

    for owner in 1..=4 {
        manager
            .play(AudioRequest::new(Arc::clone(&event)).from_owner(owner, Affiliation::Local))
            .unwrap()
            .unwrap();
    }
    assert_eq!(manager.mixer().played_paths(), ["a.wav", "b.wav", "c.wav", "a.wav"]);
}

#[test]
fn random_selection_never_repeats_the_previous_sound() {
    let mut dice = event("Dice", "a.wav");
    dice.sounds = vec!["a.wav".to_owned(), "b.wav".to_owned(), "c.wav".to_owned(), "d.wav".to_owned()];
    dice.controls = AudioControls::RANDOM;
    let mut manager = manager_with(vec![dice]);
    for name in ["b.wav", "c.wav", "d.wav"] {
        manager.register_clip(clip(name));
    }
    let event = Arc::clone(manager.event("Dice").unwrap());

    for owner in 1..=16 {
        manager
            .play(AudioRequest::new(Arc::clone(&event)).from_owner(owner, Affiliation::Local))
            .unwrap()
            .unwrap();
    }
    let paths = manager.mixer().played_paths();
    assert_eq!(paths.len(), 16);
    assert!(
        paths.windows(2).all(|pair| pair[0] != pair[1]),
        "no immediate repeat in {paths:?}"
    );
}

#[test]
fn a_single_request_chains_attack_sound_then_decay() {
    let mut unit = event("UnitAck", "ack.wav");
    unit.attack_sounds = vec!["attack.wav".to_owned()];
    unit.decay_sounds = vec!["decay.wav".to_owned()];
    let mut manager = manager_with(vec![unit]);
    manager.register_clip(clip("attack.wav"));
    manager.register_clip(clip("decay.wav"));
    let event = Arc::clone(manager.event("UnitAck").unwrap());

    manager.play(AudioRequest::new(event)).unwrap().unwrap();
    assert_eq!(manager.mixer().played_paths(), ["attack.wav"], "attack portion first");

    manager.mixer_mut().finish(crate::MixerHandle(1));
    manager.update(Duration::from_millis(16));
    assert_eq!(manager.mixer().played_paths(), ["attack.wav", "ack.wav"], "then the sound");

    manager.mixer_mut().finish(crate::MixerHandle(2));
    manager.update(Duration::from_millis(16));
    assert_eq!(
        manager.mixer().played_paths(),
        ["attack.wav", "ack.wav", "decay.wav"],
        "then the decay"
    );

    manager.mixer_mut().finish(crate::MixerHandle(3));
    manager.update(Duration::from_millis(16));
    assert_eq!(manager.playing_count(), 0, "chain exhausted");
}

#[test]
fn all_control_plays_every_sound_before_the_decay() {
    let mut parade = event("Parade", "a.wav");
    parade.sounds = vec!["a.wav".to_owned(), "b.wav".to_owned(), "c.wav".to_owned()];
    parade.controls = AudioControls::ALL;
    parade.decay_sounds = vec!["decay.wav".to_owned()];
    let mut manager = manager_with(vec![parade]);
    manager.register_clip(clip("b.wav"));
    manager.register_clip(clip("c.wav"));
    manager.register_clip(clip("decay.wav"));
    let event = Arc::clone(manager.event("Parade").unwrap());

    manager.play(AudioRequest::new(event)).unwrap().unwrap();
    let mut expected: Vec<&str> = vec!["a.wav"];
    assert_eq!(manager.mixer().played_paths(), expected);
    for (step, next) in ["b.wav", "c.wav", "decay.wav"].into_iter().enumerate() {
        manager.mixer_mut().finish(crate::MixerHandle(step as u64 + 1));
        manager.update(Duration::from_millis(16));
        expected.push(next);
        assert_eq!(manager.mixer().played_paths(), expected);
    }
    manager.mixer_mut().finish(crate::MixerHandle(4));
    manager.update(Duration::from_millis(16));
    assert_eq!(manager.playing_count(), 0);
}

#[test]
fn mixer_settings_carry_the_event_category() {
    let mut music = event("MenuMusic", "menu.mp3");
    music.sound_type = AudioType::Music;
    let mut manager = manager_with(vec![music]);
    let event = Arc::clone(manager.event("MenuMusic").unwrap());
    manager.play(AudioRequest::new(event)).unwrap().unwrap();
    match &manager.mixer().calls[0] {
        MixerCall::Play { settings, .. } => {
            assert_eq!(
                *settings,
                MixSettings {
                    category: AudioType::Music,
                    ..*settings
                }
            );
            assert_eq!(settings.category, AudioType::Music);
        }
        other => panic!("expected a play call, got {other:?}"),
    }
}
