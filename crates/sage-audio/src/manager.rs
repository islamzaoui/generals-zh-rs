//! Audio manager: event registry, request handling, and playback policy.
//!
//! Ported from: `Core/GameEngine/Source/Common/Audio/GameAudio.cpp` (`AudioManager`,
//! `shouldPlayLocally`, volume layers, mute reasons), `Core/GameEngine/Source/Common/Audio/AudioRequest.cpp`
//! (request lifecycle and delay filtering) and
//! `Core/GameEngineDevice/Source/MilesAudioDevice/MilesAudioManager.cpp`
//! (`doesViolateLimit`, `isPlayingLowerPriority`, `isPlayingAlready`, `startNextLoop`,
//! `stopAllSpeech`, `getEffectiveVolume`, `setDeviceListenerPosition`).
//!
//! The manager owns the policy — who hears what, how loud, how many at once, and what preempts
//! what — and delegates device work to an [`AudioMixer`]. Positional mixing is distance
//! attenuation plus a stereo pan derived from the listener basis; kira's own spatial tracks are
//! not used, which keeps the policy in this crate and testable without a device.
//!
//! The playback lifecycle (starting, looping, retiring, and delayed requests) lives in
//! [`crate::playback`]; this module holds the registry, the volume layers, and the public API.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use crate::AudioError;
use crate::event::{AudioControls, AudioEvent, AudioRandom, AudioType, PlayingWhich, SoundTypes};
use crate::mixer::{AudioClip, AudioMixer, MixerHandle};
use crate::playback::{PendingRequest, PlayingAudio};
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
    pub(crate) next_handle: u32,
    pub(crate) random: AudioRandom,
    pub(crate) listener: AudioListener,
    music_volume: f32,
    sound_volume: f32,
    sound_3d_volume: f32,
    speech_volume: f32,
    pub(crate) script_volume: f32,
    pub(crate) zoom_volume: f32,
    mute_reasons: MuteReasons,
    pub(crate) music_tracks: Vec<String>,
    pub(crate) current_track: Option<usize>,
    pub(crate) completed_music: BTreeMap<String, u32>,
    disallow_speech: bool,
    ambient_paused: bool,
    all_paused: bool,
    /// Number of requests dropped because the clip was not mounted.
    pub missing_clips: u32,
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
            next_handle: 1,
            random: AudioRandom::default(),
            listener: AudioListener::default(),
            music_volume: 0.5,
            sound_volume: 0.75,
            sound_3d_volume: 0.75,
            speech_volume: 1.0,
            script_volume: 1.0,
            zoom_volume: 1.0,
            mute_reasons: MuteReasons::empty(),
            music_tracks: Vec::new(),
            current_track: None,
            completed_music: BTreeMap::new(),
            disallow_speech: false,
            ambient_paused: false,
            all_paused: false,
            missing_clips: 0,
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

    /// Script-controlled volume multiplier (`m_scriptVolume`), clamped to `0.0..=1.0`.
    pub fn set_script_volume(&mut self, volume: f32) {
        self.script_volume = volume.clamp(0.0, 1.0);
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

    /// Removes a playing event, playing its decay sound first (`removeAudioEvent`).
    pub fn remove_event(&mut self, handle: AudioHandle) {
        self.pending.retain(|pending| pending.handle != handle);
        let Some(playing) = self.playing.remove(&handle) else {
            return;
        };
        if !playing.event.decay_sounds.is_empty() {
            let mut request = AudioRequest::new(Arc::clone(&playing.event));
            request.which = PlayingWhich::Decay;
            request.position = playing.position;
            request.owner = playing.owner;
            let _ = self.play(request);
        }
        self.mixer.stop(playing.mixer);
    }

    /// Stops a playing event immediately, without a decay sound
    /// (`killAudioEventImmediately`).
    pub fn kill_event(&mut self, handle: AudioHandle) {
        self.pending.retain(|pending| pending.handle != handle);
        if let Some(playing) = self.playing.remove(&handle) {
            self.mixer.stop(playing.mixer);
        }
    }

    /// Stops every handle in the affected subsystems.
    pub fn stop_audio(&mut self, which: AudioAffect) {
        self.pending
            .retain(|pending| !which.contains(affect_of(&pending.request.event)));
        let handles: Vec<AudioHandle> = self
            .playing
            .iter()
            .filter(|(_, playing)| which.contains(affect_of(&playing.event)))
            .map(|(handle, _)| *handle)
            .collect();
        for handle in handles {
            self.kill_event(handle);
        }
    }

    /// Pauses every handle in the affected subsystems.
    pub fn pause_audio(&mut self, which: AudioAffect) {
        let handles: Vec<MixerHandle> = self
            .playing
            .values()
            .filter(|playing| which.contains(affect_of(&playing.event)))
            .map(|playing| playing.mixer)
            .collect();
        for handle in handles {
            self.mixer.pause(handle);
        }
    }

    /// Resumes every handle in the affected subsystems.
    pub fn resume_audio(&mut self, which: AudioAffect) {
        let handles: Vec<MixerHandle> = self
            .playing
            .values()
            .filter(|playing| which.contains(affect_of(&playing.event)))
            .map(|playing| playing.mixer)
            .collect();
        for handle in handles {
            self.mixer.resume(handle);
        }
    }

    /// Pauses or resumes ambient world sounds (`pauseAmbient`).
    pub fn pause_ambient(&mut self, should_pause: bool) {
        if self.ambient_paused == should_pause {
            return;
        }
        self.ambient_paused = should_pause;
        let handles: Vec<MixerHandle> = self
            .playing
            .values()
            .filter(|playing| playing.event.sound_types.contains(SoundTypes::WORLD))
            .map(|playing| playing.mixer)
            .collect();
        for handle in handles {
            if should_pause {
                self.mixer.pause(handle);
            } else {
                self.mixer.resume(handle);
            }
        }
    }

    /// Changes the volume of every live instance of `name` (`adjustVolumeOfPlayingAudio`).
    pub fn adjust_volume_of_playing(&mut self, name: &str, volume: f32) {
        let entries: Vec<(MixerHandle, AudioType)> = self
            .playing
            .values()
            .filter(|playing| playing.event.name == name)
            .map(|playing| (playing.mixer, playing.event.sound_type))
            .collect();
        for (handle, category) in entries {
            let scaled = volume.clamp(0.0, 1.0) * self.group_volume(category) * self.script_volume;
            self.mixer.set_volume(handle, scaled);
        }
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
