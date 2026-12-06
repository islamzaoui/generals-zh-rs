//! Deterministic recording mixer: the test double and headless backend.
//!
//! Ported from: `Core/GameEngineDevice/Include/MilesAudioDevice/MilesAudioManager.h` for the
//! playback model (`PlayingAudio`, `PlayingAudioType`, `PlayingStatus`) the recorder mimics.
//! Split from `mixer` to keep each file within the repository's length limit.

use crate::AudioError;
use crate::mixer::{AudioClip, AudioMixer, MixSettings, MixerHandle, validate_pcm};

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
    /// Decoded PCM started (movie audio).
    PlayPcm {
        /// Sample rate in Hz.
        sample_rate: u32,
        /// Channel count.
        channels: u16,
        /// Interleaved sample count.
        sample_count: usize,
        /// Linear volume.
        volume: f32,
        /// Handle assigned by the recorder.
        handle: MixerHandle,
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
                MixerCall::Play { handle, .. } | MixerCall::PlayPcm { handle, .. } => {
                    playing.push(*handle);
                }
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

    fn play_pcm(
        &mut self,
        samples: &[i16],
        sample_rate: u32,
        channels: u16,
        volume: f32,
    ) -> Result<MixerHandle, AudioError> {
        validate_pcm(samples, sample_rate, channels).map_err(|reason| AudioError::Playback {
            path: "<pcm>".to_owned(),
            reason,
        })?;
        self.next_handle += 1;
        let handle = MixerHandle(self.next_handle);
        self.calls.push(MixerCall::PlayPcm {
            sample_rate,
            channels,
            sample_count: samples.len(),
            volume,
            handle,
        });
        Ok(handle)
    }

    fn is_finished(&self, handle: MixerHandle) -> bool {
        self.finished.contains(&handle)
    }
}
