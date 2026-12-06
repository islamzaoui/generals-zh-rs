//! Audio manager: event registry, request handling, and playback policy.
//!
//! Ported from: `Core/GameEngine/Source/Common/Audio/GameAudio.cpp` (`AudioManager`,
//! `shouldPlayLocally`, volume layers, mute reasons), `Core/GameEngine/Source/Common/Audio/AudioRequest.cpp`
//! (request lifecycle and delay filtering) and
//! `Core/GameEngineDevice/Source/MilesAudioDevice/MilesAudioManager.cpp`
//! (`doesViolateLimit`, `isPlayingLowerPriority`, `isPlayingAlready`, `startNextLoop`,
//! `stopAllSpeech`, `getEffectiveVolume`, `setDeviceListenerPosition`).
//!
//! The manager owns the policy â€” who hears what, how loud, how many at once, and what preempts
//! what â€” and delegates device work to an [`AudioMixer`]. Positional mixing is distance
//! attenuation plus a stereo pan derived from the listener basis; kira's own spatial tracks are
//! not used, which keeps the policy in this crate and testable without a device.
//!
//! The playback lifecycle (starting, looping, retiring, and delayed requests) lives in
//! [`crate::playback`]; this module holds the registry, the volume layers, and the public API.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use crate::AudioError;
use crate::event::{AudioControls, AudioEvent, AudioRandom, AudioType, SoundTypes};
use crate::mixer::{AudioClip, AudioMixer};
use crate::playback::{PendingRequest, PlayingAudio, SelectionState};
use crate::types::{AudioAffect, AudioListener, AudioRequest, MuteReasons, VolumeType};

/// Which subsystem an event belongs to, for `AudioAffect` filtering.
pub(crate) fn affect_of(event: &AudioEvent) -> AudioAffect {
    match event.sound_type {
        AudioType::Music | AudioType::Streaming => AudioAffect::MUSIC,
        AudioType::SoundEffect if event.sound_types.contains(SoundTypes::VOICE) => {
            AudioAffect::SPEECH
        }
        AudioType::SoundEffect => AudioAffect::SOUND | AudioAffect::SOUND_3D,
    }
}

/// Slot of a [`VolumeType`] in the per-subsystem script-volume layers.
pub(crate) fn volume_index(which: VolumeType) -> usize {
    match which {
        VolumeType::Music => 0,
        VolumeType::Sound => 1,
        VolumeType::Sound3D => 2,
        VolumeType::Speech => 3,
    }
}

/// Handle of a playing or queued sound, allocated like the upstream `AudioHandle` pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioHandle(pub u32);

/// The port's `AudioManager`.
pub struct AudioManager<M: AudioMixer> {
    pub(crate) mixer: M,
    pub(crate) events: BTreeMap<String, Arc<AudioEvent>>,
    pub(crate) clips: BTreeMap<String, AudioClip>,
    pub(crate) playing: BTreeMap<AudioHandle, PlayingAudio>,
    pub(crate) pending: Vec<PendingRequest>,
    /// Round-robin / random-no-repeat cursors per event and sound list (`m_playingAudioIndex`).
    pub(crate) selection: BTreeMap<String, SelectionState>,
    pub(crate) next_handle: u32,
    pub(crate) random: AudioRandom,
    pub(crate) listener: AudioListener,
    music_volume: f32,
    sound_volume: f32,
    sound_3d_volume: f32,
    speech_volume: f32,
    pub(crate) script_volumes: [f32; 4],
    pub(crate) zoom_volume: f32,
    mute_reasons: MuteReasons,
    /// Per-subsystem on/off switches (`m_musicOn` and siblings), indexed by [`volume_index`].
    on: [bool; 4],
    /// Named per-event volume overrides (`m_adjustedVolumes`); `-1` upstream means "no override".
    pub(crate) volume_overrides: BTreeMap<String, f32>,
    pub(crate) music_tracks: Vec<String>,
    pub(crate) current_track: Option<usize>,
    pub(crate) completed_music: BTreeMap<String, u32>,
    disallow_speech: bool,
    pub(crate) ambient_paused: bool,
    all_paused: bool,
    /// Number of requests dropped because the clip was not mounted.
    pub missing_clips: u32,
    /// Cross-event live-sound cap from `AudioSettings` sample counts, when configured.
    pub(crate) sample_pool_cap: Option<usize>,
    /// 3-D range-fade parameters from `AudioSettings`.
    pub(crate) spatial: crate::settings::SpatialSettings,
}

impl<M: AudioMixer> AudioManager<M> {
    /// Creates a manager around a mixer.
    #[must_use]
    pub fn new(mixer: M) -> Self {
        Self {
            mixer,
            events: BTreeMap::new(),
            clips: BTreeMap::new(),
            playing: BTreeMap::new(),
            pending: Vec::new(),
            selection: BTreeMap::new(),
            next_handle: 1,
            random: AudioRandom::default(),
            listener: AudioListener::default(),
            music_volume: 0.5,
            sound_volume: 0.75,
            sound_3d_volume: 0.75,
            speech_volume: 1.0,
            script_volumes: [1.0; 4],
            zoom_volume: 1.0,
            mute_reasons: MuteReasons::empty(),
            on: [true; 4],
            volume_overrides: BTreeMap::new(),
            music_tracks: Vec::new(),
            current_track: None,
            completed_music: BTreeMap::new(),
            disallow_speech: false,
            ambient_paused: false,
            all_paused: false,
            missing_clips: 0,
            sample_pool_cap: None,
            spatial: crate::settings::SpatialSettings::default(),
        }
    }

    /// The mixer, for tests and diagnostics.
    pub fn mixer(&self) -> &M {
        &self.mixer
    }

    /// Mutable access to the mixer.
    pub fn mixer_mut(&mut self) -> &mut M {
        &mut self.mixer
    }

    /// Registers an event definition, replacing one with the same name.
    pub fn register_event(&mut self, event: AudioEvent) {
        self.events.insert(event.name.clone(), Arc::new(event));
    }

    /// Number of registered events.
    #[must_use]
    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    /// Looks an event up by name.
    #[must_use]
    pub fn event(&self, name: &str) -> Option<&Arc<AudioEvent>> {
        self.events.get(name)
    }

    /// Names of every registered event, sorted.
    #[must_use]
    pub fn registered_names(&self) -> Vec<&str> {
        self.events.keys().map(String::as_str).collect()
    }

    /// Whether any sound the event can select is mounted as a clip.
    #[must_use]
    pub fn has_clip_for(&self, event: &AudioEvent) -> bool {
        let mut candidates: Vec<&String> = Vec::new();
        for list in [
            &event.sounds,
            &event.sounds_morning,
            &event.sounds_evening,
            &event.sounds_night,
            &event.attack_sounds,
            &event.decay_sounds,
        ] {
            candidates.extend(list.iter());
        }
        if !event.filename.is_empty() {
            candidates.push(&event.filename);
        }
        candidates
            .iter()
            .any(|candidate| self.clips.contains_key(candidate.as_str()))
    }

    /// Mounts the bytes of a sound file under its virtual path.
    pub fn register_clip(&mut self, clip: AudioClip) {
        self.clips.insert(clip.path.clone(), clip);
    }

    /// Number of mounted clips.
    #[must_use]
    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    /// Sets the listener used for attenuation, panning, and audibility.
    pub fn set_listener(&mut self, listener: AudioListener) {
        self.listener = listener;
    }

    /// The current listener.
    #[must_use]
    pub fn listener(&self) -> AudioListener {
        self.listener
    }

    /// Sets the group volume for one subsystem, clamped to `0.0..=1.0`.
    pub fn set_volume(&mut self, which: VolumeType, volume: f32) {
        let volume = volume.clamp(0.0, 1.0);
        match which {
            VolumeType::Music => self.music_volume = volume,
            VolumeType::Sound => self.sound_volume = volume,
            VolumeType::Sound3D => self.sound_3d_volume = volume,
            VolumeType::Speech => self.speech_volume = volume,
        }
    }

    /// Group volume for one subsystem.
    #[must_use]
    pub fn volume(&self, which: VolumeType) -> f32 {
        match which {
            VolumeType::Music => self.music_volume,
            VolumeType::Sound => self.sound_volume,
            VolumeType::Sound3D => self.sound_3d_volume,
            VolumeType::Speech => self.speech_volume,
        }
    }

    /// Script-controlled volume multiplier for every subsystem, clamped to `0.0..=1.0`
    /// (`m_scriptVolume`; upstream keeps one per subsystem, see [`Self::set_script_volume_for`]).
    pub fn set_script_volume(&mut self, volume: f32) {
        let volume = volume.clamp(0.0, 1.0);
        self.script_volumes = [volume; 4];
    }

    /// Script volume layer for one subsystem (`m_scriptMusicVolume` and its siblings).
    pub fn set_script_volume_for(&mut self, which: VolumeType, volume: f32) {
        self.script_volumes[volume_index(which)] = volume.clamp(0.0, 1.0);
    }

    /// Script volume layer currently in effect for one subsystem.
    #[must_use]
    pub fn script_volume_for(&self, which: VolumeType) -> f32 {
        self.script_volumes[volume_index(which)]
    }

    /// Zoom volume used to scale 3-D sounds (`set3DVolumeAdjustment`), clamped to `0.0..=1.0`.
    pub fn set_zoom_volume(&mut self, volume: f32) {
        self.zoom_volume = volume.clamp(0.0, 1.0);
    }

    /// Whether speech is currently suppressed.
    #[must_use]
    pub fn disallow_speech(&self) -> bool {
        self.disallow_speech
    }

    /// Suppresses speech, as `AudioManager::setDisallowSpeech` does.
    pub fn set_disallow_speech(&mut self, disallow: bool) {
        self.disallow_speech = disallow;
    }

    /// Adds a mute reason, pausing audio when the first reason is raised.
    pub fn mute(&mut self, reason: MuteReasons) {
        let was_muted = !self.mute_reasons.is_empty();
        self.mute_reasons |= reason;
        if !was_muted && !self.mute_reasons.is_empty() {
            self.pause_all();
        }
    }

    /// Removes a mute reason, resuming when no reason remains.
    pub fn unmute(&mut self, reason: MuteReasons) {
        self.mute_reasons.remove(reason);
        if self.mute_reasons.is_empty() {
            self.resume_all();
        }
    }

    /// Current mute reasons.
    #[must_use]
    pub fn mute_reasons(&self) -> MuteReasons {
        self.mute_reasons
    }

    /// Whether new starts are currently blocked: any mute reason is raised or every sound is
    /// paused. Upstream mute zeroes the system volumes (`muteAudio`), so a request accepted
    /// while muted starts silent or not at all; the port refuses the start instead.
    pub(crate) fn starts_blocked(&self) -> bool {
        !self.mute_reasons.is_empty() || self.all_paused
    }

    /// Whether one subsystem is on (`isOn`): the first matching flag in music, sound,
    /// sound-3D, speech order decides, as upstream's if/else chain does.
    #[must_use]
    pub fn is_on(&self, which: AudioAffect) -> bool {
        if which.contains(AudioAffect::MUSIC) {
            self.on[volume_index(VolumeType::Music)]
        } else if which.contains(AudioAffect::SOUND) {
            self.on[volume_index(VolumeType::Sound)]
        } else if which.contains(AudioAffect::SOUND_3D) {
            self.on[volume_index(VolumeType::Sound3D)]
        } else {
            self.on[volume_index(VolumeType::Speech)]
        }
    }

    /// Turns subsystems on or off (`setOn`); requests for a silenced subsystem do not start.
    pub fn set_on(&mut self, on: bool, which: AudioAffect) {
        for (flag, index) in [
            (AudioAffect::MUSIC, volume_index(VolumeType::Music)),
            (AudioAffect::SOUND, volume_index(VolumeType::Sound)),
            (AudioAffect::SOUND_3D, volume_index(VolumeType::Sound3D)),
            (AudioAffect::SPEECH, volume_index(VolumeType::Speech)),
        ] {
            if which.contains(flag) {
                self.on[index] = on;
            }
        }
    }

    /// Whether the volume layer a request would be billed to is on.
    pub(crate) fn layer_on(&self, which: VolumeType) -> bool {
        self.on[volume_index(which)]
    }

    /// Named volume override currently registered for `name`, if any.
    #[must_use]
    pub fn audio_event_volume_override(&self, name: &str) -> Option<f32> {
        self.volume_overrides.get(name).copied()
    }

    /// Registers (or with `-1.0` clears) the named volume override
    /// (`setAudioEventVolumeOverride`): live instances are re-scaled immediately and later
    /// requests for the event start at the override instead of the event volume.
    pub fn set_audio_event_volume_override(&mut self, name: &str, volume: f32) {
        if name.is_empty() {
            self.volume_overrides.clear();
            return;
        }
        // The upstream "-1 means clear" sentinel is exact by construction.
        if (volume + 1.0).abs() < f32::EPSILON {
            self.volume_overrides.remove(name);
            return;
        }
        self.adjust_volume_of_playing(name, volume);
        self.volume_overrides.insert(name.to_owned(), volume);
    }

    /// Enables or disables one named event (`setAudioEventEnabled`): disabling registers a
    /// zero override, enabling clears it.
    pub fn set_audio_event_enabled(&mut self, name: &str, enable: bool) {
        self.set_audio_event_volume_override(name, if enable { -1.0 } else { 0.0 });
    }

    /// Stops every live instance of events disabled through the override registry and drops
    /// their queued requests (`removeDisabledEvents`); returns how many instances were stopped.
    pub fn remove_disabled_events(&mut self) -> usize {
        let disabled: Vec<String> = self
            .volume_overrides
            .iter()
            .filter(|(_, volume)| **volume == 0.0)
            .map(|(name, _)| name.clone())
            .collect();
        self.pending
            .retain(|pending| !disabled.iter().any(|name| pending.request.event.name == *name));
        let handles: Vec<AudioHandle> = self
            .playing
            .iter()
            .filter(|(_, playing)| disabled.iter().any(|name| playing.event.name == *name))
            .map(|(handle, _)| *handle)
            .collect();
        let removed = handles.len();
        for handle in handles {
            self.kill_event(handle);
        }
        removed
    }

    /// Number of live handles, excluding queued requests.
    #[must_use]
    pub fn playing_count(&self) -> usize {
        self.playing.len()
    }

    /// Number of requests waiting on their start delay.
    #[must_use]
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Volume and pitch a live handle was started with, for diagnostics and tests.
    #[must_use]
    pub fn playing_settings(&self, handle: AudioHandle) -> Option<(f32, f32)> {
        self.playing
            .get(&handle)
            .map(|playing| (playing.volume, playing.pitch))
    }

    /// Number of live handles for one event name.
    #[must_use]
    pub fn count_playing_event(&self, name: &str) -> usize {
        self.playing
            .values()
            .filter(|playing| playing.event.name == name)
            .count()
    }

    /// Whether the handle is still playing (`isCurrentlyPlaying`).
    #[must_use]
    pub fn is_currently_playing(&self, handle: AudioHandle) -> bool {
        self.playing.contains_key(&handle)
            || self.pending.iter().any(|pending| pending.handle == handle)
    }

    /// Plays an event, applying the upstream policy.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::UnknownEvent`] when the request names an unregistered event, or the
    /// mixer's error when the device refuses playback.
    pub fn play(&mut self, request: AudioRequest) -> Result<Option<AudioHandle>, AudioError> {
        if !self.events.contains_key(&request.event.name) {
            return Err(AudioError::UnknownEvent(request.event.name.clone()));
        }
        // Muted or fully paused audio never starts: upstream mute drives the system volumes
        // to zero, so the audible equivalent is to refuse the start.
        if self.starts_blocked() {
            return Ok(None);
        }
        let layer = crate::playback::volume_type_for(
            &request.event,
            crate::playback::is_positional(&request.event, &request),
        );
        if !self.layer_on(layer) {
            return Ok(None);
        }
        if self.audio_event_volume_override(&request.event.name) == Some(0.0) {
            return Ok(None);
        }
        if !self.should_play_locally(&request) {
            return Ok(None);
        }
        if request.event.sound_types.contains(SoundTypes::VOICE) && self.disallow_speech {
            return Ok(None);
        }
        if self.is_playing_already(&request)
            && !request.event.controls.contains(AudioControls::INTERRUPT)
        {
            return Ok(None);
        }
        if self.does_violate_limit(&request.event) && !self.kill_lowest_priority(&request.event) {
            return Ok(None);
        }
        // Device sample pool: when every voice is busy, only a request that outranks a
        // playing sound may take a slot (cross-event preemption).
        if let Some(cap) = self.sample_pool_cap {
            if self.playing.len() >= cap && !self.preempt_lowest_priority(&request.event) {
                return Ok(None);
            }
        }

        let handle = self.allocate_handle();
        let delay = self.request_delay(&request.event);
        if delay > 0.0 {
            self.pending.push(PendingRequest {
                handle,
                request,
                remaining_ms: delay,
            });
            return Ok(Some(handle));
        }
        self.start(handle, &request)?;
        Ok(Some(handle))
    }

    /// Advances delayed requests and retires finished sounds.
    ///
    /// `elapsed` is the wall time since the previous update, which the delayed-request filter and
    /// loop restarts both consume.
    pub fn update(&mut self, elapsed: Duration) {
        self.advance_pending(elapsed);
        self.retire_finished();
    }

    /// Pauses every sound, used when the window loses focus.
    pub fn pause_all(&mut self) {
        self.all_paused = true;
        self.pause_audio(AudioAffect::ALL);
    }

    /// Resumes everything paused by [`Self::pause_all`].
    pub fn resume_all(&mut self) {
        if !self.all_paused {
            return;
        }
        self.all_paused = false;
        self.resume_audio(AudioAffect::ALL);
    }
}
