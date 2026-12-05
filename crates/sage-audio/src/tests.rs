//! Behavioural tests for the audio manager and its event rules.

use std::sync::Arc;
use std::time::Duration;

use crate::{
    Affiliation, AudioAffect, AudioClip, AudioControls, AudioError, AudioEvent, AudioListener,
    AudioManager, AudioPriority, AudioRequest, AudioType, MixSettings, MixerCall, MuteReasons,
    PlayingWhich, RecordingMixer, SoundTypes, TimeOfDay, VolumeType,
};

fn clip(name: &str) -> AudioClip {
    AudioClip::new(name, vec![0u8; 4])
}

fn event(name: &str, sound: &str) -> AudioEvent {
    let mut event = AudioEvent::new(name);
    event.sounds = vec![sound.to_owned()];
    event.volume = 1.0;
    event
}

fn manager_with(events: Vec<AudioEvent>) -> AudioManager<RecordingMixer> {
    let mut manager = AudioManager::new(RecordingMixer::new());
    for event in events {
        for sound in &event.sounds {
            manager.register_clip(clip(sound));
        }
        manager.register_event(event);
    }
    manager.set_volume(VolumeType::Sound, 1.0);
    manager.set_volume(VolumeType::Sound3D, 1.0);
    manager.set_volume(VolumeType::Music, 1.0);
    manager.set_volume(VolumeType::Speech, 1.0);
    manager
}

#[test]
fn plays_a_registered_event_at_the_group_volume() {
    let mut manager = manager_with(vec![event("TankFire", "tank_fire.wav")]);
    let request = AudioRequest::new(Arc::clone(manager.event("TankFire").unwrap()));
    let handle = manager.play(request).unwrap().expect("plays");

    let played = manager.mixer().calls.first().cloned().unwrap();
    match played {
        MixerCall::Play { path, settings, .. } => {
            assert_eq!(path, "tank_fire.wav");
            assert_eq!(settings.volume, 1.0);
            assert_eq!(settings.category, AudioType::SoundEffect);
        }
        other => panic!("expected a play call, got {other:?}"),
    }
    assert!(manager.is_currently_playing(handle));
    assert_eq!(manager.count_playing_event("TankFire"), 1);
}

#[test]
fn group_volume_and_script_volume_scale_playback() {
    let mut manager = manager_with(vec![event("TankFire", "tank_fire.wav")]);
    manager.set_volume(VolumeType::Sound, 0.5);
    manager.set_script_volume(0.5);
    let request = AudioRequest::new(Arc::clone(manager.event("TankFire").unwrap()));
    manager.play(request).unwrap().unwrap();

    let handle = crate::AudioHandle(1);
    let (volume, _) = manager.playing_settings(handle).unwrap();
    assert!((volume - 0.25).abs() < 1e-6, "0.5 group * 0.5 script");
}

#[test]
fn unknown_events_are_reported() {
    let mut manager = manager_with(vec![]);
    let request = AudioRequest::new(Arc::new(AudioEvent::new("Missing")));
    assert!(matches!(
        manager.play(request),
        Err(AudioError::UnknownEvent(name)) if name == "Missing"
    ));
}

#[test]
fn unmounted_clips_are_counted_and_not_played() {
    let mut manager = AudioManager::new(RecordingMixer::new());
    manager.register_event(event("TankFire", "tank_fire.wav"));
    let request = AudioRequest::new(Arc::clone(manager.event("TankFire").unwrap()));
    let handle = manager.play(request).unwrap().expect("handle reserved");
    assert_eq!(manager.missing_clips, 1);
    assert_eq!(manager.mixer().calls, Vec::<MixerCall>::new());
    assert!(!manager.is_currently_playing(handle), "nothing was started");
}

#[test]
fn limit_prevents_extra_instances() {
    let mut fire = event("TankFire", "tank_fire.wav");
    fire.limit = 1;
    let mut manager = manager_with(vec![fire]);
    let event = Arc::clone(manager.event("TankFire").unwrap());

    let first = manager
        .play(AudioRequest::new(Arc::clone(&event)))
        .unwrap()
        .unwrap();
    // A different owner bypasses the "already playing" rule but not the limit, so the oldest
    // instance is retired instead of a second one starting.
    let second = AudioRequest::new(Arc::clone(&event)).from_owner(7, Affiliation::Enemy);
    let replacement = manager.play(second).unwrap().expect("replacement starts");
    assert_ne!(first, replacement);
    assert_eq!(manager.count_playing_event("TankFire"), 1);
    assert!(!manager.is_currently_playing(first));
}

#[test]
fn hitting_the_event_limit_replaces_its_oldest_instance() {
    let mut quiet = event("AmbientBird", "bird.wav");
    quiet.priority = AudioPriority::Low;
    let mut loud = event("Explosion", "boom.wav");
    loud.priority = AudioPriority::High;
    loud.limit = 1;
    let mut manager = manager_with(vec![quiet, loud]);

    let bird = Arc::clone(manager.event("AmbientBird").unwrap());
    manager.play(AudioRequest::new(bird)).unwrap().unwrap();

    let boom = Arc::clone(manager.event("Explosion").unwrap());
    let first = manager
        .play(AudioRequest::new(Arc::clone(&boom)).from_owner(3, Affiliation::Local))
        .unwrap()
        .unwrap();
    // The second explosion hits the event's limit, so its oldest instance is stopped first.
    let second = manager
        .play(AudioRequest::new(boom).from_owner(4, Affiliation::Local))
        .unwrap()
        .unwrap();

    assert!(!manager.is_currently_playing(first), "replaced");
    assert!(manager.is_currently_playing(second));
    assert_eq!(manager.count_playing_event("Explosion"), 1);
    assert_eq!(manager.count_playing_event("AmbientBird"), 1, "untouched");
}

#[test]
fn pool_preemption_drops_the_quietest_other_event() {
    let mut quiet = event("AmbientBird", "bird.wav");
    quiet.priority = AudioPriority::Low;
    let mut loud = event("Explosion", "boom.wav");
    loud.priority = AudioPriority::High;
    let mut manager = manager_with(vec![quiet, loud]);

    let bird = Arc::clone(manager.event("AmbientBird").unwrap());
    manager.play(AudioRequest::new(bird)).unwrap().unwrap();

    let boom = Arc::clone(manager.event("Explosion").unwrap());
    assert!(manager.is_playing_lower_priority(&boom));
    assert!(manager.preempt_lowest_priority(&boom));
    assert_eq!(manager.count_playing_event("AmbientBird"), 0);
    assert!(
        !manager.preempt_lowest_priority(&boom),
        "nothing quieter left"
    );
}

#[test]
fn interrupt_control_allows_replacing_the_same_owner_sound() {
    let mut plain = event("TankFire", "tank_fire.wav");
    plain.sounds = vec!["tank_fire.wav".to_owned()];
    let mut interrupting = plain.clone();
    interrupting.name = "TankFireInterrupt".to_owned();
    interrupting.controls = AudioControls::INTERRUPT;

    let mut manager = manager_with(vec![plain, interrupting]);
    let plain_event = Arc::clone(manager.event("TankFire").unwrap());
    let interrupt_event = Arc::clone(manager.event("TankFireInterrupt").unwrap());

    let request = || AudioRequest::new(Arc::clone(&plain_event)).from_owner(1, Affiliation::Local);
    assert!(manager.play(request()).unwrap().is_some());
    assert_eq!(
        manager.play(request()).unwrap(),
        None,
        "same owner, same event"
    );

    let interrupting_request =
        || AudioRequest::new(Arc::clone(&interrupt_event)).from_owner(1, Affiliation::Local);
    assert!(manager.play(interrupting_request()).unwrap().is_some());
    assert!(manager.play(interrupting_request()).unwrap().is_some());
}

#[test]
fn distance_attenuates_and_pans_positional_sounds() {
    let mut boom = event("Explosion", "boom.wav");
    boom.min_distance = 10.0;
    boom.max_distance = 100.0;
    let mut manager = manager_with(vec![boom]);
    manager.set_listener(AudioListener {
        position: [0.0, 0.0, 0.0],
        forward: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, 1.0],
    });

    let event = Arc::clone(manager.event("Explosion").unwrap());
    let handle = manager
        .play(AudioRequest::new(Arc::clone(&event)).at_position([0.0, 55.0, 0.0]))
        .unwrap()
        .unwrap();

    let (volume, _) = manager.playing_settings(handle).unwrap();
    assert!((volume - 0.5).abs() < 1e-5, "halfway between min and max");

    let right = manager
        .play(
            AudioRequest::new(event)
                .at_position([55.0, 0.0, 0.0])
                .from_owner(2, Affiliation::Local),
        )
        .unwrap()
        .unwrap();
    assert!(manager.playing_settings(right).is_some());

    let pans: Vec<f32> = manager
        .mixer()
        .calls
        .iter()
        .filter_map(|call| match call {
            MixerCall::Play { settings, .. } => Some(settings.pan),
            _ => None,
        })
        .collect();
    assert_eq!(pans.len(), 2);
    assert!(
        pans[0].abs() < 1e-5,
        "in front of the listener pans centred"
    );
    assert!(pans[1] > 0.9, "to the listener's right pans right");
}

#[test]
fn beyond_max_distance_the_sound_is_silent() {
    let mut boom = event("Explosion", "boom.wav");
    boom.max_distance = 50.0;
    let mut manager = manager_with(vec![boom]);
    let event = Arc::clone(manager.event("Explosion").unwrap());
    let handle = manager
        .play(AudioRequest::new(event).at_position([400.0, 0.0, 0.0]))
        .unwrap()
        .unwrap();
    let (volume, _) = manager.playing_settings(handle).unwrap();
    assert_eq!(volume, 0.0);
}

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
