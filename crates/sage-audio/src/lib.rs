//! Cross-platform audio engine replacing Miles Sound System.
//!
//! Ported from: `Core/GameEngine/Source/Common/Audio/` (`GameAudio.cpp`, `AudioRequest.cpp`,
//! `AudioEventRTS.cpp`, `MiscAudio.cpp`), `Core/GameEngine/Include/Common/AudioEventInfo.h`, and
//! `Core/GameEngineDevice/Source/MilesAudioDevice/MilesAudioManager.cpp`.
//!
//! Layering:
//!
//! * [`event`] is the runtime view of an `AudioEventInfo`: priorities, sound types, controls, and
//!   the per-instance selection rules (volume jitter, pitch range, time-of-day lists).
//! * [`mixer`] is the device boundary. [`mixer::KiraMixer`] plays through `kira` and
//!   [`mixer::RecordingMixer`] is the deterministic double the tests use.
//! * [`manager::AudioManager`] holds every policy the upstream manager owns — the event registry,
//!   request validation, audibility classes, limits and preemption, delayed requests, looping,
//!   department volumes, mute reasons, music rotation, and listener placement.
//!
//! Deliberate deviations from the Miles implementation, recorded for later phases:
//!
//! * the mixer is polled from [`manager::AudioManager::update`] instead of receiving a completion
//!   callback from the MSS timer thread, because the port has no audio callback thread;
//! * 3-D placement is distance attenuation plus linear stereo panning computed in the manager
//!   instead of a dedicated 3-D provider;
//! * `MAXPROVIDERS` provider selection, speaker-type negotiation, and the audio file cache are
//!   device concerns that no longer exist under `kira`, so the provider/speaker accessors are not
//!   ported; the shell's `SpeakerType` preference is consumed by the launcher instead.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub(crate) mod adpcm;
pub mod control;
pub mod event;
pub mod ini;
pub mod manager;
pub mod mixer;
pub mod music;
pub mod playback;
pub mod policy;
pub mod recording;
pub mod settings;
pub mod types;

#[cfg(test)]
mod tests;

pub use event::{
    AudioControls, AudioEvent, AudioPriority, AudioRandom, AudioType, PlayingWhich, SoundTypes,
    TimeOfDay,
};
pub use manager::{AudioHandle, AudioManager};
pub use mixer::{
    AudioClip, AudioMixer, KiraMixer, MixSettings, MixerCall, MixerHandle, RecordingMixer,
};
pub use types::{Affiliation, AudioAffect, AudioListener, AudioRequest, MuteReasons, VolumeType};

/// Audio subsystem errors.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    /// Failed to initialize the audio backend.
    #[error("audio backend initialization failed: {0}")]
    BackendInit(String),
    /// A sound file could not be decoded.
    #[error("could not decode '{path}': {reason}")]
    Decode {
        /// Virtual path of the file.
        path: String,
        /// Decoder message.
        reason: String,
    },
    /// The backend refused playback.
    #[error("could not play '{path}': {reason}")]
    Playback {
        /// Virtual path of the file.
        path: String,
        /// Backend message.
        reason: String,
    },
    /// A request named an event that is not registered.
    #[error("unknown audio event '{0}'")]
    UnknownEvent(String),
}
