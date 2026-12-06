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
use sage_audio::ini::{AudioEventInfo, AudioSettings, MiscAudio};
use sage_audio::{
    Affiliation, AudioClip, AudioControls, AudioEvent, AudioListener, AudioManager, AudioMixer,
    AudioPriority, AudioRequest, AudioType, KiraMixer, MuteReasons, RecordingMixer, SoundTypes,
    VolumeType,
};
use sage_vfs::VirtualFileSystem;
use tracing::{info, warn};

mod retail_loading;

use retail_loading::load_retail_audio;

/// Candidate locations of the sound-effect table, most specific first.
///
/// Kept for the media tests and flat installs; the retail loader also folds these in at the
/// sound-effects stage.
#[allow(dead_code)]
pub const AUDIO_INI_CANDIDATES: [&str; 2] = [
    "Data/INI/SoundEffects.ini",
    "Data/INI/Default/SoundEffects.ini",
];

/// Candidate directories a bare sound filename is resolved against.
pub const AUDIO_DIRECTORIES: [&str; 3] = ["", "Data/Audio/", "Data/INI/"];

/// INI directories loaded at startup, in upstream `AudioManager::init` order: settings first,
/// then music, sound effects, speech, and voice (each `Default` before its override directory),
/// with misc audio last so its event references resolve.
pub const AUDIO_INI_DIRECTORIES: [&str; 10] = [
    "Data/INI/AudioSettings",
    "Data/INI/Default/Music",
    "Data/INI/Music",
    "Data/INI/Default/SoundEffects",
    "Data/INI/SoundEffects",
    "Data/INI/Default/Speech",
    "Data/INI/Speech",
    "Data/INI/Default/Voice",
    "Data/INI/Voice",
    "Data/INI/MiscAudio",
];

/// Converts a typed `AudioEvent` INI record into the manager's runtime event. `sound_type` is
/// the block kind's type (`AudioEvent`/`MusicTrack`/`DialogEvent`), matching upstream's
/// `m_soundType` assignment during parsing â€” never inferred from the filename.
#[must_use]
pub fn runtime_audio_event(name: &str, info: &AudioEventInfo, sound_type: AudioType) -> AudioEvent {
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
    event.sound_type = sound_type;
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
    fn apply_audio_settings(&mut self, settings: &AudioSettings);
    fn set_listener(&mut self, listener: AudioListener);
    fn set_muted(&mut self, muted: bool);
    fn pause_all(&mut self);
    fn resume_all(&mut self);
    fn play_named(&mut self, name: &str) -> bool;
    fn play_movie_pcm(&mut self, samples: &[i16], sample_rate: u32, channels: u16) -> bool;
    fn add_music_track(&mut self, track: &str);
    #[allow(dead_code)]
    fn music_track_count(&self) -> usize;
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

    fn apply_audio_settings(&mut self, settings: &AudioSettings) {
        AudioManager::apply_audio_settings(self, settings);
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

    fn play_movie_pcm(&mut self, samples: &[i16], sample_rate: u32, channels: u16) -> bool {
        // Gating (muted/paused/speech layer) and the speech volume live in the manager.
        matches!(self.play_pcm(samples, sample_rate, channels), Ok(Some(_)))
    }

    fn add_music_track(&mut self, track: &str) {
        AudioManager::add_music_track(self, track);
    }

    fn music_track_count(&self) -> usize {
        AudioManager::music_tracks(self).len()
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
    audio_settings: Option<AudioSettings>,
    misc_audio: Option<MiscAudio>,
}

impl LauncherAudio {
    /// Builds the audio subsystem from the mounted assets.
    ///
    /// When audio is disabled (`-noaudio`) or no device can be opened, the manager still runs over
    /// [`RecordingMixer`] so the event registry, listener, and timing stay exercised in headless
    /// runs and the launcher keeps exactly one code path.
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

        let retail = load_retail_audio(vfs, None);
        if let Some(settings) = &retail.settings {
            manager.apply_audio_settings(settings);
        }
        let mut events = 0;
        let mut mounted = 0;
        let mut paths: BTreeSet<String> = BTreeSet::new();
        for event in retail.events {
            for sound in sound_files(&event) {
                paths.insert(sound);
            }
            if !event.name.is_empty() {
                let is_music = event.sound_type == AudioType::Music;
                let name = event.name.clone();
                manager.register_event(event);
                events += 1;
                if is_music && retail.music_tracks.contains(&name) {
                    manager.add_music_track(&name);
                }
            }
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
            audio_settings: retail.settings,
            misc_audio: retail.misc_audio,
        }
    }

    /// The `AudioSettings` record parsed at startup, if the assets carried one.
    #[allow(dead_code)]
    #[must_use]
    pub fn audio_settings(&self) -> Option<&AudioSettings> {
        self.audio_settings.as_ref()
    }

    /// The `MiscAudio` cue table parsed at startup, if the assets carried one.
    #[allow(dead_code)]
    #[must_use]
    pub fn misc_audio(&self) -> Option<&MiscAudio> {
        self.misc_audio.as_ref()
    }

    /// Number of music tracks in the manager's rotation.
    #[allow(dead_code)]
    #[must_use]
    pub fn music_track_count(&self) -> usize {
        self.manager.music_track_count()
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

    /// Plays one decoded movie-audio PCM chunk at the speech volume. Returns false when
    /// muted/paused (focus loss), the speech layer is off, or the chunk is unusable.
    pub fn play_movie_pcm(&mut self, samples: &[i16], sample_rate: u32, channels: u16) -> bool {
        self.manager.play_movie_pcm(samples, sample_rate, channels)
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

/// Reads a sound file by its canonical path, falling back to the legacy bare-name locations.
fn resolve_clip(vfs: &VirtualFileSystem, sound: &str) -> Option<Vec<u8>> {
    if let Ok(Some(bytes)) = vfs.read(sound) {
        return Some(bytes);
    }
    let base = sound.rsplit('/').next().unwrap_or(sound);
    for directory in AUDIO_DIRECTORIES {
        let path = format!("{directory}{base}");
        if let Ok(Some(bytes)) = vfs.read(&path) {
            return Some(bytes);
        }
    }
    None
}
