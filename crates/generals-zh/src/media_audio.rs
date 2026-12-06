//! Launcher audio: `SoundEffects.ini` to the runtime event table, and the live manager.
//!
//! Ported from: `Core/GameEngine/Source/Common/Audio/GameAudio.cpp` (`TheAudio` startup and
//! `AudioManager::addAudioEventInfo`/`update`), `Core/GameEngine/Include/Common/AudioEventInfo.h`
//! for the INI-to-runtime event mapping, and
//! `Core/GameEngineDevice/Source/MilesAudioDevice/MilesAudioManager.cpp` for the device-backed
//! manager the launcher drives.
//!
//! The launcher owns one [`LauncherAudio`] for the whole run: the sound-effect table is parsed with
//! `game-logic`'s typed `AudioEvent` table, every event is registered with the manager, the sound
//! files those events reference are mounted as clips, and the listener follows the camera every
//! frame so positional attenuation and panning run in the live loop.

use std::collections::BTreeSet;
use std::time::Duration;

use game_client::UiTransitionEvent;
use game_logic::launch::OptionPreferences;
use sage_audio::ini::AudioEventInfo;
use sage_audio::{
    Affiliation, AudioClip, AudioControls, AudioEvent, AudioListener, AudioManager, AudioMixer,
    AudioPriority, AudioRequest, AudioType, KiraMixer, MuteReasons, RecordingMixer, SoundTypes,
    VolumeType,
};
use sage_ini::parse_document;
use sage_vfs::VirtualFileSystem;
use tracing::{info, warn};

use crate::media::first_existing;

/// Candidate locations of the sound-effect table, most specific first.
pub const AUDIO_INI_CANDIDATES: [&str; 2] = [
    "Data/INI/SoundEffects.ini",
    "Data/INI/Default/SoundEffects.ini",
];

/// Candidate directories a bare sound filename is resolved against.
pub const AUDIO_DIRECTORIES: [&str; 3] = ["", "Data/Audio/", "Data/INI/"];

/// Converts a typed `AudioEvent` INI record into the manager's runtime event.
#[must_use]
pub fn runtime_audio_event(name: &str, info: &AudioEventInfo) -> AudioEvent {
    let mut event = AudioEvent::new(name);
    event.filename.clone_from(&info.filename);
    event.volume = info.volume;
    event.volume_shift = info.volume_shift;
    event.min_volume = info.min_volume;
    event.pitch_shift_min = info.pitch_shift[0];
    event.pitch_shift_max = info.pitch_shift[1];
    // The INI pair is in seconds; the manager's delay filter works in milliseconds.
    event.delay_min_ms = delay_ms(info.delay[0]);
    event.delay_max_ms = delay_ms(info.delay[1]);
    event.limit = u32::try_from(info.limit.max(0)).unwrap_or(0);
    event.loop_count = u32::try_from(info.loop_count.max(0)).unwrap_or(0);
    event.priority = AudioPriority::from_token(&info.priority).unwrap_or(AudioPriority::Normal);
    event.sound_types = SoundTypes::from_tokens(&info.sound_type).unwrap_or_default();
    event.controls = AudioControls::from_tokens(&info.control).unwrap_or_default();
    event.sounds.clone_from(&info.sounds);
    event.sounds_morning.clone_from(&info.sounds_morning);
    event.sounds_evening.clone_from(&info.sounds_evening);
    event.sounds_night.clone_from(&info.sounds_night);
    event.attack_sounds.clone_from(&info.attack);
    event.decay_sounds.clone_from(&info.decay);
    event.low_pass_frequency = info.low_pass_cutoff;
    event.min_distance = info.min_range;
    event.max_distance = info.max_range;
    // `AudioType` is not an INI row upstream either: music tracks are the events whose file is a
    // streamed track, which the shell selects by name when it starts the music manager.
    event.sound_type = if info.filename.is_empty() {
        AudioType::SoundEffect
    } else {
        AudioType::Music
    };
    event
}

/// Converts an INI delay in seconds to the manager's millisecond window.
fn delay_ms(seconds: f32) -> u32 {
    if !seconds.is_finite() || seconds <= 0.0 {
        return 0;
    }
    u32::try_from(Duration::from_secs_f32(seconds).as_millis()).unwrap_or(u32::MAX)
}

/// The manager operations the launcher needs, so a device-backed and a silent manager can be held
/// in one field.
trait AudioRuntime {
    fn register_event(&mut self, event: AudioEvent);
    fn register_clip(&mut self, clip: AudioClip);
    fn update(&mut self, elapsed: Duration);
    fn set_volume(&mut self, which: VolumeType, volume: f32);
    fn set_listener(&mut self, listener: AudioListener);
    fn set_muted(&mut self, muted: bool);
    fn pause_all(&mut self);
    fn resume_all(&mut self);
    fn play_named(&mut self, name: &str) -> bool;
    fn first_playable(&self) -> Option<String>;
    fn event_count(&self) -> usize;
    fn clip_count(&self) -> usize;
    fn playing_count(&self) -> usize;
}

impl<M: AudioMixer> AudioRuntime for AudioManager<M> {
    fn register_event(&mut self, event: AudioEvent) {
        AudioManager::register_event(self, event);
    }

    fn register_clip(&mut self, clip: AudioClip) {
        AudioManager::register_clip(self, clip);
    }

    fn update(&mut self, elapsed: Duration) {
        AudioManager::update(self, elapsed);
    }

    fn set_volume(&mut self, which: VolumeType, volume: f32) {
        AudioManager::set_volume(self, which, volume);
    }

    fn set_listener(&mut self, listener: AudioListener) {
        AudioManager::set_listener(self, listener);
    }

    fn set_muted(&mut self, muted: bool) {
        if muted {
            self.mute(MuteReasons::WINDOW_FOCUS);
        } else {
            self.unmute(MuteReasons::WINDOW_FOCUS);
        }
    }

    fn pause_all(&mut self) {
        AudioManager::pause_all(self);
    }

    fn resume_all(&mut self) {
        AudioManager::resume_all(self);
    }

    fn play_named(&mut self, name: &str) -> bool {
        let Some(event) = self.event(name).cloned() else {
            return false;
        };
        matches!(
            self.play(AudioRequest::new(event).from_owner(0, Affiliation::Local)),
            Ok(Some(_))
        )
    }

    fn first_playable(&self) -> Option<String> {
        let mut names: Vec<&str> = self
            .registered_names()
            .into_iter()
            .filter(|name| {
                self.event(name)
                    .is_some_and(|event| self.has_clip_for(event))
            })
            .collect();
        names.sort_unstable();
        names.first().map(|name| (*name).to_owned())
    }

    fn event_count(&self) -> usize {
        AudioManager::event_count(self)
    }

    fn clip_count(&self) -> usize {
        AudioManager::clip_count(self)
    }

    fn playing_count(&self) -> usize {
        AudioManager::playing_count(self)
    }
}

/// The launcher's audio subsystem.
pub struct LauncherAudio {
    manager: Box<dyn AudioRuntime>,
    device_backed: bool,
    mounted: usize,
    registries: (usize, usize),
}

impl LauncherAudio {
    /// Builds the audio subsystem from the mounted assets.
    ///
    /// When audio is disabled (`-noaudio`) or no device can be opened, the manager still runs over
    /// [`RecordingMixer`] so the event registry, listener, and timing stay exercised in headless
    /// runs and the launcher keeps exactly one code path.
    #[must_use]
    pub fn start(enabled: bool, vfs: &VirtualFileSystem) -> Self {
        Self::start_with_preferences(enabled, vfs, None)
    }

    /// Applies the `Options.ini` subsystem volumes (`MusicVolume`, `SFXVolume`, `SFX3DVolume`,
    /// `VoiceVolume`), mirroring how the video volume follows the same preferences file. Values
    /// the file does not set keep the manager defaults.
    ///
    /// The `media.rs` startup call site (outside this file's ownership) should prefer
    /// [`Self::start_with_preferences`]; this entry point stays for preference changes at runtime.
    #[allow(dead_code)]
    pub fn apply_preferences(&mut self, preferences: &OptionPreferences) {
        apply_preferences_to(&mut *self.manager, preferences);
    }

    /// Builds the audio subsystem and applies the launch preferences before the first cue,
    /// the audio half of upstream `parseAudioSettingsDefinition` overriding the
    /// `AudioSettings.ini` defaults from `Options.ini`.
    #[must_use]
    pub fn start_with_preferences(
        enabled: bool,
        vfs: &VirtualFileSystem,
        preferences: Option<&OptionPreferences>,
    ) -> Self {
        let (mut manager, device_backed): (Box<dyn AudioRuntime>, bool) = if enabled {
            match KiraMixer::new() {
                Ok(mixer) => (Box::new(AudioManager::new(mixer)), true),
                Err(failure) => {
                    warn!(%failure, "Audio device unavailable; running the silent mixer");
                    (Box::new(AudioManager::new(RecordingMixer::new())), false)
                }
            }
        } else {
            info!("Audio disabled by the command line");
            (Box::new(AudioManager::new(RecordingMixer::new())), false)
        };

        let mut events = 0;
        let mut mounted = 0;
        let mut paths: BTreeSet<String> = BTreeSet::new();
        if let Some((path, text)) = first_existing(vfs, &AUDIO_INI_CANDIDATES) {
            match sage_ini::parse_ini(&text, &path) {
                Ok(document) => match parse_document::<AudioEventInfo>(&document) {
                    Ok(records) => {
                        for record in records {
                            let name = record.name.clone().unwrap_or_default();
                            let event = runtime_audio_event(&name, &record.value);
                            for sound in sound_files(&event) {
                                paths.insert(sound);
                            }
                            if !event.name.is_empty() {
                                manager.register_event(event);
                                events += 1;
                            }
                        }
                    }
                    Err(failure) => {
                        warn!(%failure, %path, "Could not parse the sound-effect table");
                    }
                },
                Err(failure) => warn!(%failure, %path, "Could not tokenize the sound-effect table"),
            }
        } else {
            info!("No SoundEffects.ini was found in the mounted assets");
        }

        for sound in paths {
            if let Some(bytes) = resolve_clip(vfs, &sound) {
                manager.register_clip(AudioClip::new(sound, bytes));
                mounted += 1;
            }
        }

        if let Some(preferences) = preferences {
            apply_preferences_to(&mut *manager, preferences);
        }

        let registries = (manager.event_count(), manager.clip_count());
        info!(
            events,
            clips = mounted,
            device_backed,
            "Audio subsystem initialized"
        );
        Self {
            manager,
            device_backed,
            mounted,
            registries,
        }
    }

    /// Whether a real device is in use.
    #[must_use]
    pub fn is_device_backed(&self) -> bool {
        self.device_backed
    }

    /// Number of mounted clips.
    #[must_use]
    pub fn mounted_clips(&self) -> usize {
        self.mounted
    }

    /// Registered events and mounted clips.
    #[must_use]
    pub fn registries(&self) -> (usize, usize) {
        self.registries
    }

    /// Number of live handles the manager currently owns.
    #[must_use]
    pub fn playing_count(&self) -> usize {
        self.manager.playing_count()
    }

    /// Advances the manager with the frame clock.
    pub fn tick(&mut self, elapsed: Duration) {
        self.manager.update(elapsed);
    }

    /// Moves the listener with the camera.
    pub fn set_listener(&mut self, position: [f32; 3], forward: [f32; 3]) {
        self.manager.set_listener(AudioListener {
            position,
            forward,
            up: [0.0, 0.0, 1.0],
        });
    }

    /// Mutes or unmutes for window focus.
    pub fn set_focused(&mut self, focused: bool) {
        self.manager.set_muted(!focused);
    }

    /// Pauses every sound before the window is suspended.
    pub fn suspend(&mut self) {
        self.manager.pause_all();
    }

    /// Resumes after suspension.
    pub fn resume(&mut self) {
        self.manager.resume_all();
    }

    /// Plays one named event registered from the mounted SoundEffects.ini table.
    pub fn play_named(&mut self, name: &str) -> bool {
        self.manager.play_named(name)
    }

    /// Plays sound effects emitted by the WND transition scheduler.
    pub fn play_transition_events(&mut self, events: impl IntoIterator<Item = UiTransitionEvent>) {
        for event in events {
            match event {
                UiTransitionEvent::PlaySound(name) => {
                    if !self.play_named(name) {
                        tracing::debug!(
                            event = name,
                            "WND transition sound event has no playable clip"
                        );
                    }
                }
            }
        }
    }

    /// Plays the first event that has a mounted clip, so a fresh install still proves the decode
    /// and mixing path end to end. Gameplay dispatch replaces this cue with real events once the
    /// object and drawable ports land (Phase 4.4).
    #[must_use]
    pub fn play_startup_cue(&mut self) -> Option<String> {
        let name = self.manager.first_playable()?;
        if self.manager.play_named(&name) {
            Some(name)
        } else {
            None
        }
    }
}

/// Every sound filename an event can select.
fn sound_files(event: &AudioEvent) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    for list in [
        &event.sounds,
        &event.sounds_morning,
        &event.sounds_evening,
        &event.sounds_night,
        &event.attack_sounds,
        &event.decay_sounds,
    ] {
        for entry in list {
            if !entry.is_empty() && !files.contains(entry) {
                files.push(entry.clone());
            }
        }
    }
    if !event.filename.is_empty() && !files.contains(&event.filename) {
        files.push(event.filename.clone());
    }
    files
}

/// Applies the `Options.ini` subsystem volumes to one runtime. `game-logic` exposes no 3-D
/// accessor, so `SFX3DVolume` (upstream `OptionPreferences::get3DSoundVolume`) is read from the
/// preference file directly, with the same clamp as the typed accessors.
fn apply_preferences_to(manager: &mut dyn AudioRuntime, preferences: &OptionPreferences) {
    if let Some(volume) = preferences.music_volume() {
        manager.set_volume(VolumeType::Music, volume);
    }
    if let Some(volume) = preferences.sound_volume() {
        manager.set_volume(VolumeType::Sound, volume);
    }
    if let Some(volume) = sound_3d_volume(preferences) {
        manager.set_volume(VolumeType::Sound3D, volume);
    }
    if let Some(volume) = preferences.voice_volume() {
        manager.set_volume(VolumeType::Speech, volume);
    }
}

/// `Options.ini` `SFX3DVolume`, clamped to `0.0..=1.0`.
fn sound_3d_volume(preferences: &OptionPreferences) -> Option<f32> {
    preferences
        .file
        .get("Options", "SFX3DVolume")?
        .value
        .parse::<f32>()
        .ok()
        .map(|volume| volume.clamp(0.0, 1.0))
}

/// Reads a sound file, trying the bare name and then the audio directories.
fn resolve_clip(vfs: &VirtualFileSystem, sound: &str) -> Option<Vec<u8>> {
    for directory in AUDIO_DIRECTORIES {
        let path = format!("{directory}{sound}");
        if let Ok(Some(bytes)) = vfs.read(&path) {
            return Some(bytes);
        }
    }
    None
}
