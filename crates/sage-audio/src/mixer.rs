//! Mixer abstraction and the `kira`-backed implementation.
//!
//! Ported from: `Core/GameEngineDevice/Include/MilesAudioDevice/MilesAudioManager.h` for the
//! playback model (`PlayingAudio`, `PlayingAudioType`, `PlayingStatus`) and
//! `Core/GameEngineDevice/Source/MilesAudioDevice/MilesAudioManager.cpp` for how a prepared sound
//! is handed to the device (`playSample`, `playSample3D`, `playStream`).
//!
//! The mixer is a trait so the manager's rules (limits, priorities, volumes, looping) can be
//! exercised without an audio device: [`KiraMixer`] is the real backend and [`RecordingMixer`] is
//! the deterministic test double. Spatial placement is computed by the manager (distance
//! attenuation plus stereo pan) and handed to the backend as a plain volume/pan pair, which keeps
//! the backend free of listener state.

use std::collections::BTreeMap;

use kira::AudioManager;
use kira::AudioManagerSettings;
use kira::DefaultBackend;
use kira::Tween;
use kira::sound::PlaybackState;
use kira::sound::static_sound::StaticSoundData;

use crate::AudioError;
use crate::event::AudioType;

/// A sound source: raw file bytes plus the virtual path they came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioClip {
    /// Virtual path inside the mounted game assets.
    pub path: String,
    /// File bytes (`.wav`, `.mp3`, `.ogg`, `.flac`).
    pub bytes: Vec<u8>,
}

impl AudioClip {
    /// Builds a clip from a path and its bytes.
    #[must_use]
    pub fn new(path: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            path: path.into(),
            bytes,
        }
    }
}

/// Where and how loud a prepared sound should be mixed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixSettings {
    /// Linear volume in `0.0..=1.0` after every attenuation and group volume is applied.
    pub volume: f32,
    /// Stereo pan in `-1.0` (left) `..=1.0` (right).
    pub pan: f32,
    /// Playback-rate multiplier, which shifts pitch.
    pub pitch: f32,
    /// Sound category, which selects the mixer group.
    pub category: AudioType,
}

impl Default for MixSettings {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
            pitch: 1.0,
            category: AudioType::SoundEffect,
        }
    }
}

/// Opaque mixer-side playback identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MixerHandle(pub u64);

/// Playback backend.
pub trait AudioMixer {
    /// Starts a clip and returns the backend handle.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError`] when the bytes cannot be decoded or the backend refuses playback.
    fn play(&mut self, clip: &AudioClip, settings: MixSettings) -> Result<MixerHandle, AudioError>;

    /// Stops playback immediately.
    fn stop(&mut self, handle: MixerHandle);

    /// Pauses playback, keeping the position.
    fn pause(&mut self, handle: MixerHandle);

    /// Resumes paused playback.
    fn resume(&mut self, handle: MixerHandle);

    /// Changes the volume of a playing sound.
    fn set_volume(&mut self, handle: MixerHandle, volume: f32);

    /// Whether the backend finished (or rejected) this handle.
    fn is_finished(&self, handle: MixerHandle) -> bool;
}

/// `kira`-backed mixer using the platform default device.
pub struct KiraMixer {
    manager: AudioManager<DefaultBackend>,
    handles: BTreeMap<MixerHandle, kira::sound::static_sound::StaticSoundHandle>,
    next_handle: u64,
}

impl KiraMixer {
    /// Opens the default audio device.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError::BackendInit`] when no device can be opened.
    pub fn new() -> Result<Self, AudioError> {
        let manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default())
            .map_err(|error| AudioError::BackendInit(error.to_string()))?;
        Ok(Self {
            manager,
            handles: BTreeMap::new(),
            next_handle: 1,
        })
    }

    fn handle_for(&mut self) -> MixerHandle {
        let handle = MixerHandle(self.next_handle);
        self.next_handle += 1;
        handle
    }
}

/// Converts a linear volume to decibels, flooring at silence instead of `-inf`.
fn linear_to_db(volume: f32) -> f32 {
    let volume = volume.clamp(0.0, 1.0);
    if volume <= 0.0 {
        return -96.0;
    }
    20.0 * volume.log10()
}

impl AudioMixer for KiraMixer {
    fn play(&mut self, clip: &AudioClip, settings: MixSettings) -> Result<MixerHandle, AudioError> {
        let data = StaticSoundData::from_cursor(std::io::Cursor::new(clip.bytes.clone())).map_err(
            |error| AudioError::Decode {
                path: clip.path.clone(),
                reason: error.to_string(),
            },
        )?;
        let data = data
            .volume(linear_to_db(settings.volume))
            .playback_rate(f64::from(settings.pitch.max(0.01)))
            .panning(settings.pan.clamp(-1.0, 1.0));
        let sound = self
            .manager
            .play(data)
            .map_err(|error| AudioError::Playback {
                path: clip.path.clone(),
                reason: error.to_string(),
            })?;
        let handle = self.handle_for();
        self.handles.insert(handle, sound);
        Ok(handle)
    }

    fn stop(&mut self, handle: MixerHandle) {
        if let Some(mut sound) = self.handles.remove(&handle) {
            sound.stop(Tween::default());
        }
    }

    fn pause(&mut self, handle: MixerHandle) {
        if let Some(sound) = self.handles.get_mut(&handle) {
            sound.pause(Tween::default());
        }
    }

    fn resume(&mut self, handle: MixerHandle) {
        if let Some(sound) = self.handles.get_mut(&handle) {
            sound.resume(Tween::default());
        }
    }

    fn set_volume(&mut self, handle: MixerHandle, volume: f32) {
        if let Some(sound) = self.handles.get_mut(&handle) {
            sound.set_volume(linear_to_db(volume), Tween::default());
        }
    }

    fn is_finished(&self, handle: MixerHandle) -> bool {
        match self.handles.get(&handle) {
            Some(sound) => sound.state() == PlaybackState::Stopped,
            None => true,
        }
    }
}

/// One call recorded by [`RecordingMixer`].
#[derive(Debug, Clone, PartialEq)]
pub enum MixerCall {
    /// A clip started.
    Play {
        /// Virtual path.
        path: String,
        /// Mix settings used.
        settings: MixSettings,
        /// Handle assigned by the recorder.
        handle: MixerHandle,
    },
    /// Playback stopped.
    Stop(MixerHandle),
    /// Playback paused.
    Pause(MixerHandle),
    /// Playback resumed.
    Resume(MixerHandle),
    /// Volume changed.
    Volume {
        /// Handle whose volume changed.
        handle: MixerHandle,
        /// New linear volume.
        volume: f32,
    },
}

/// Deterministic mixer used by tests and headless runs; it records every call.
#[derive(Debug, Default)]
pub struct RecordingMixer {
    /// Calls in the order they were made.
    pub calls: Vec<MixerCall>,
    /// Handles the recorder reported as finished.
    pub finished: Vec<MixerHandle>,
    next_handle: u64,
}

impl RecordingMixer {
    /// Creates an empty recorder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks a handle as finished, as a device would when a sound ends.
    pub fn finish(&mut self, handle: MixerHandle) {
        self.finished.push(handle);
    }

    /// Handles whose last recorded state is "playing".
    #[must_use]
    pub fn playing(&self) -> Vec<MixerHandle> {
        let mut playing: Vec<MixerHandle> = Vec::new();
        for call in &self.calls {
            match call {
                MixerCall::Play { handle, .. } => playing.push(*handle),
                MixerCall::Stop(handle) => playing.retain(|item| item != handle),
                _ => {}
            }
        }
        playing.retain(|handle| !self.finished.contains(handle));
        playing
    }

    /// Paths of the clips that started, in order.
    #[must_use]
    pub fn played_paths(&self) -> Vec<&str> {
        self.calls
            .iter()
            .filter_map(|call| match call {
                MixerCall::Play { path, .. } => Some(path.as_str()),
                _ => None,
            })
            .collect()
    }
}

impl AudioMixer for RecordingMixer {
    fn play(&mut self, clip: &AudioClip, settings: MixSettings) -> Result<MixerHandle, AudioError> {
        if clip.bytes.is_empty() {
            return Err(AudioError::Decode {
                path: clip.path.clone(),
                reason: "empty clip".to_owned(),
            });
        }
        self.next_handle += 1;
        let handle = MixerHandle(self.next_handle);
        self.calls.push(MixerCall::Play {
            path: clip.path.clone(),
            settings,
            handle,
        });
        Ok(handle)
    }

    fn stop(&mut self, handle: MixerHandle) {
        self.calls.push(MixerCall::Stop(handle));
    }

    fn pause(&mut self, handle: MixerHandle) {
        self.calls.push(MixerCall::Pause(handle));
    }

    fn resume(&mut self, handle: MixerHandle) {
        self.calls.push(MixerCall::Resume(handle));
    }

    fn set_volume(&mut self, handle: MixerHandle, volume: f32) {
        self.calls.push(MixerCall::Volume { handle, volume });
    }

    fn is_finished(&self, handle: MixerHandle) -> bool {
        self.finished.contains(&handle)
    }
}
