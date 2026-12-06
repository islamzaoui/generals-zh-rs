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
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};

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
    /// Low-pass cutoff as a fraction of the sample rate (`1.0` = open). `kira` offers no
    /// per-sound filter (effects are track-level), so the manager has already applied the
    /// volume-equivalent occlusion fallback; backends that can filter may apply it too.
    pub low_pass: f32,
}

impl Default for MixSettings {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
            pitch: 1.0,
            category: AudioType::SoundEffect,
            low_pass: 1.0,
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

    /// Fades a playing sound to `volume` over `duration_ms` (music crossfades); the default
    /// implementation steps straight to the target.
    fn fade_volume(&mut self, handle: MixerHandle, volume: f32, duration_ms: u32) {
        let _ = duration_ms;
        self.set_volume(handle, volume);
    }

    /// Whether the backend finished (or rejected) this handle.
    fn is_finished(&self, handle: MixerHandle) -> bool;
}

/// Builds static sound data from interleaved i16 PCM samples (movie audio, and the
/// ADPCM fallback below). Mono samples are duplicated into both channels, as a mono
/// source plays through the stereo output.
pub(crate) fn static_data_from_pcm(
    samples: &[i16],
    sample_rate: u32,
    channels: u16,
) -> StaticSoundData {
    let scale = |sample: i16| f32::from(sample) / 32768.0;
    let frames: Vec<kira::Frame> = if channels <= 1 {
        samples.iter().map(|sample| kira::Frame::from_mono(scale(*sample))).collect()
    } else {
        samples
            .chunks_exact(2)
            .map(|pair| kira::Frame::new(scale(pair[0]), scale(pair[1])))
            .collect()
    };
    StaticSoundData {
        sample_rate,
        frames: frames.into(),
        settings: kira::sound::static_sound::StaticSoundSettings::default(),
        slice: None,
    }
}

/// Decodes one clip's bytes to static sound data. Kept free of the device so the decode path
/// is testable headless, and so [`KiraMixer`] decodes each clip once and caches the result.
///
/// When `kira` refuses the bytes and they are an IMA-ADPCM WAV, the bounded hand decoder in
/// [`crate::adpcm`] decompresses them to PCM first — the `AIL_decompress_ADPCM` step of the
/// upstream Miles sample cache, which `kira`'s symphonia PCM codec cannot perform.
pub(crate) fn decode_static(bytes: &[u8]) -> Result<StaticSoundData, String> {
    match StaticSoundData::from_cursor(std::io::Cursor::new(bytes.to_vec())) {
        Ok(data) => Ok(data),
        Err(error) => {
            if crate::adpcm::is_ima_adpcm(bytes) {
                let pcm = crate::adpcm::decode_ima_adpcm(bytes)?;
                if pcm.samples.is_empty() {
                    return Err("IMA-ADPCM WAV decoded to no samples".to_owned());
                }
                Ok(static_data_from_pcm(&pcm.samples, pcm.sample_rate, pcm.channels))
            } else {
                Err(error.to_string())
            }
        }
    }
}

/// Duration of one clip in milliseconds (`MilesAudioManager::getFileLength`-equivalent),
/// decoded from its header/data through the same path playback uses.
#[must_use]
pub fn clip_duration_ms(clip: &AudioClip) -> Option<f64> {
    decode_static(&clip.bytes)
        .ok()
        .map(|data| data.duration().as_secs_f64() * 1000.0)
}

/// One live `kira` sound, static (decoded once, cached) or streaming (decoder per play).
enum KiraHandle {
    Static(kira::sound::static_sound::StaticSoundHandle),
    Streaming(StreamingSoundHandle<kira::sound::FromFileError>),
}

/// `kira`-backed mixer using the platform default device.
pub struct KiraMixer {
    manager: AudioManager<DefaultBackend>,
    handles: BTreeMap<MixerHandle, KiraHandle>,
    /// Decoded static sounds by clip path, so a repeated play never re-decodes.
    cache: BTreeMap<String, StaticSoundData>,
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
            cache: BTreeMap::new(),
            next_handle: 1,
        })
    }

    fn handle_for(&mut self) -> MixerHandle {
        let handle = MixerHandle(self.next_handle);
        self.next_handle += 1;
        handle
    }

    /// Drops backend handles whose sound already finished, so the map cannot grow unbounded.
    fn prune_finished(&mut self) {
        let finished: Vec<MixerHandle> = self
            .handles
            .iter()
            .filter(|(_, sound)| match sound {
                KiraHandle::Static(sound) => sound.state() == PlaybackState::Stopped,
                KiraHandle::Streaming(sound) => sound.state() == PlaybackState::Stopped,
            })
            .map(|(handle, _)| *handle)
            .collect();
        for handle in finished {
            self.handles.remove(&handle);
        }
    }

    fn tween(duration_ms: u32) -> Tween {
        Tween {
            duration: std::time::Duration::from_millis(u64::from(duration_ms)),
            ..Tween::default()
        }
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
        self.prune_finished();
        let volume = linear_to_db(settings.volume);
        let pitch = f64::from(settings.pitch.max(0.01));
        let pan = settings.pan.clamp(-1.0, 1.0);
        let decode_error = |reason: String| AudioError::Decode {
            path: clip.path.clone(),
            reason,
        };
        let playback_error = |reason: String| AudioError::Playback {
            path: clip.path.clone(),
            reason,
        };
        let handle = self.handle_for();
        // Music and streaming events stream (the decoder reads the retained bytes
        // incrementally, so nothing is fully decoded up front); sound effects decode once
        // and are served from the cache on every repeat play.
        let sound = match settings.category {
            AudioType::Music | AudioType::Streaming => {
                let data = StreamingSoundData::from_cursor(std::io::Cursor::new(clip.bytes.clone()))
                    .map_err(|error| decode_error(error.to_string()))?
                    .volume(volume)
                    .playback_rate(pitch)
                    .panning(pan);
                let sound = self
                    .manager
                    .play(data)
                    .map_err(|error| playback_error(error.to_string()))?;
                KiraHandle::Streaming(sound)
            }
            AudioType::SoundEffect => {
                let cached = if let Some(data) = self.cache.get(&clip.path) {
                    data.clone()
                } else {
                    let data = decode_static(&clip.bytes).map_err(decode_error)?;
                    self.cache.insert(clip.path.clone(), data.clone());
                    data
                };
                let data = cached.volume(volume).playback_rate(pitch).panning(pan);
                let sound = self
                    .manager
                    .play(data)
                    .map_err(|error| playback_error(error.to_string()))?;
                KiraHandle::Static(sound)
            }
        };
        self.handles.insert(handle, sound);
        Ok(handle)
    }

    fn stop(&mut self, handle: MixerHandle) {
        if let Some(sound) = self.handles.remove(&handle) {
            match sound {
                KiraHandle::Static(mut sound) => sound.stop(Tween::default()),
                KiraHandle::Streaming(mut sound) => sound.stop(Tween::default()),
            }
        }
    }

    fn pause(&mut self, handle: MixerHandle) {
        match self.handles.get_mut(&handle) {
            Some(KiraHandle::Static(sound)) => sound.pause(Tween::default()),
            Some(KiraHandle::Streaming(sound)) => sound.pause(Tween::default()),
            None => {}
        }
    }

    fn resume(&mut self, handle: MixerHandle) {
        match self.handles.get_mut(&handle) {
            Some(KiraHandle::Static(sound)) => sound.resume(Tween::default()),
            Some(KiraHandle::Streaming(sound)) => sound.resume(Tween::default()),
            None => {}
        }
    }

    fn set_volume(&mut self, handle: MixerHandle, volume: f32) {
        match self.handles.get_mut(&handle) {
            Some(KiraHandle::Static(sound)) => {
                sound.set_volume(linear_to_db(volume), Tween::default());
            }
            Some(KiraHandle::Streaming(sound)) => {
                sound.set_volume(linear_to_db(volume), Tween::default());
            }
            None => {}
        }
    }

    fn fade_volume(&mut self, handle: MixerHandle, volume: f32, duration_ms: u32) {
        let tween = if duration_ms == 0 {
            Tween::default()
        } else {
            Self::tween(duration_ms)
        };
        match self.handles.get_mut(&handle) {
            Some(KiraHandle::Static(sound)) => sound.set_volume(linear_to_db(volume), tween),
            Some(KiraHandle::Streaming(sound)) => sound.set_volume(linear_to_db(volume), tween),
            None => {}
        }
    }

    fn is_finished(&self, handle: MixerHandle) -> bool {
        match self.handles.get(&handle) {
            Some(KiraHandle::Static(sound)) => sound.state() == PlaybackState::Stopped,
            Some(KiraHandle::Streaming(sound)) => sound.state() == PlaybackState::Stopped,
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
    /// Volume fading toward a target.
    Fade {
        /// Handle whose volume is fading.
        handle: MixerHandle,
        /// Target linear volume.
        volume: f32,
        /// Fade duration in milliseconds.
        duration_ms: u32,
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

    fn fade_volume(&mut self, handle: MixerHandle, volume: f32, duration_ms: u32) {
        self.calls.push(MixerCall::Fade {
            handle,
            volume,
            duration_ms,
        });
    }

    fn is_finished(&self, handle: MixerHandle) -> bool {
        self.finished.contains(&handle)
    }
}
