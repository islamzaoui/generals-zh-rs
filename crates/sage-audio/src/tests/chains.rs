// Selection, chaining, and volume-routing tests split out of more to respect the file-length limit.
use super::*;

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


