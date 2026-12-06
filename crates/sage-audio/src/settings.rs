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

use crate::event::SoundTypes;
use crate::ini::AudioSettings;
use crate::manager::{AudioHandle, AudioManager};
use crate::mixer::{AudioMixer, clip_duration_ms};
use crate::types::{AudioRequest, length};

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
            .map(|count| usize::try_from((*count).max(0)).unwrap_or(0))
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

impl<M: AudioMixer> AudioManager<M> {
    /// Distance attenuation (`MilesAudioManager::getEffectiveVolume`): `ST_GLOBAL` events use
    /// the `AudioSettings` global ranges when configured, and the range fade raises the
    /// falloff to the configured exponent instead of ramping linearly.
    pub(crate) fn attenuation(&self, request: &AudioRequest, position: Option<[f32; 3]>) -> f32 {
        let Some(position) = position else {
            return 1.0;
        };
        let distance = length([
            position[0] - self.listener.position[0],
            position[1] - self.listener.position[1],
            position[2] - self.listener.position[2],
        ]);
        let (min_distance, max_distance) =
            if request.event.sound_types.contains(SoundTypes::GLOBAL) && self.spatial.global_max > 0.0 {
                (self.spatial.global_min, self.spatial.global_max)
            } else {
                (request.event.min_distance, request.event.max_distance)
            };
        if max_distance <= 0.0 || distance <= min_distance {
            return 1.0;
        }
        if distance >= max_distance {
            return 0.0;
        }
        let span = (max_distance - min_distance).max(f32::EPSILON);
        let falloff = (distance - min_distance) / span;
        if self.spatial.use_range_fade {
            1.0 - falloff.powf(self.spatial.exponent)
        } else {
            1.0 - falloff
        }
    }

    pub(crate) fn pan(&self, position: Option<[f32; 3]>) -> f32 {
        let Some(position) = position else {
            return 0.0;
        };
        let offset = [
            position[0] - self.listener.position[0],
            position[1] - self.listener.position[1],
            position[2] - self.listener.position[2],
        ];
        let distance = length(offset);
        if distance <= f32::EPSILON {
            return 0.0;
        }
        let right = self.listener.right();
        let right_length = length(right);
        if right_length <= f32::EPSILON {
            return 0.0;
        }
        (crate::types::dot(offset, right) / (distance * right_length)).clamp(-1.0, 1.0)
    }

}
