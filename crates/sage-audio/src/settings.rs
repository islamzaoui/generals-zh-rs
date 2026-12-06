//! `AudioSettings` application: sample-pool cap, 3-D range fade, file lengths, and fades.
//!
//! Ported from: `Core/GameEngine/Include/Common/AudioSettings.h` (`AudioSettings`),
//! `Core/GameEngine/Source/Common/Audio/GameAudio.cpp` (`AudioManager::init` volume layers)
//! and `Core/GameEngineDevice/Source/MilesAudioDevice/MilesAudioManager.cpp`
//! (`getFileLength`, the sample-pool limits in `doesViolateLimit`'s device siblings,
//! `getEffectiveVolume`'s range fade).
//!
//! These are part of [`crate::AudioManager`]; they need the manager's fields, so the `impl`
//! block lives in its own module to keep each file within the repository's length limit.

use crate::ini::AudioSettings;
use crate::manager::{AudioHandle, AudioManager};
use crate::mixer::{AudioMixer, clip_duration_ms};

/// 3-D range-fade parameters from `AudioSettings` (global ranges apply to `ST_GLOBAL` events).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SpatialSettings {
    /// Whether distance attenuation follows the range-fade exponent instead of a linear ramp.
    pub(crate) use_range_fade: bool,
    /// Exponent of the range fade (`3DSoundRangeVolumeFadeExponent`).
    pub(crate) exponent: f32,
    /// Global minimum range for `ST_GLOBAL` events (`GlobalMinRange`).
    pub(crate) global_min: f32,
    /// Global maximum range for `ST_GLOBAL` events (`GlobalMaxRange`).
    pub(crate) global_max: f32,
}

impl Default for SpatialSettings {
    fn default() -> Self {
        Self {
            use_range_fade: false,
            exponent: 1.0,
            global_min: 0.0,
            global_max: 0.0,
        }
    }
}

impl<M: AudioMixer> AudioManager<M> {
    /// Applies a parsed `AudioSettings` record: the sample-pool cap is the sum of the
    /// configured 2-D, 3-D, and streaming voices (ignored while every count is zero), and
    /// the 3-D range fade takes the settings' exponent and global ranges.
    pub fn apply_audio_settings(&mut self, settings: &AudioSettings) {
        let voices: usize = [settings.sample_count_2d, settings.sample_count_3d, settings.stream_count]
            .iter()
            .filter(|count| **count > 0)
            .map(|count| (*count).max(0) as usize)
            .sum();
        self.sample_pool_cap = (voices > 0).then_some(voices);
        self.spatial = SpatialSettings {
            use_range_fade: settings.use_3d_range_fade,
            exponent: settings.range_fade_exponent,
            #[allow(clippy::cast_precision_loss)]
            global_min: settings.global_min_range as f32,
            #[allow(clippy::cast_precision_loss)]
            global_max: settings.global_max_range as f32,
        };
    }

    /// Caps simultaneous live sounds across all events; `None` means unlimited. When the
    /// pool is full a new request may still pre-empt a lower-priority sound.
    pub fn set_sample_pool_cap(&mut self, cap: Option<usize>) {
        self.sample_pool_cap = cap;
    }

    /// The sample-pool cap currently in effect, if any.
    #[must_use]
    pub fn sample_pool_cap(&self) -> Option<usize> {
        self.sample_pool_cap
    }

    /// Duration in milliseconds of a mounted clip (`getFileLength`), decoded through the
    /// same path playback uses; `None` when the clip is not mounted or cannot be decoded.
    #[must_use]
    pub fn file_length_ms(&self, path: &str) -> Option<f64> {
        self.clips.get(path).and_then(clip_duration_ms)
    }

    /// Fades one live handle toward `volume` over `duration_ms` (music crossfades).
    /// Returns whether the handle was live.
    pub fn fade_event_volume(
        &mut self,
        handle: AudioHandle,
        volume: f32,
        duration_ms: u32,
    ) -> bool {
        let Some(playing) = self.playing.get(&handle) else {
            return false;
        };
        let mixer = playing.mixer;
        self.mixer.fade_volume(mixer, volume.clamp(0.0, 1.0), duration_ms);
        true
    }
}
