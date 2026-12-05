//! Request and subsystem types shared by the manager and its playback layer.
//!
//! Ported from: `Core/GameEngine/Include/Common/GameAudio.h` (`AudioAffect`,
//! `AudioManager::MuteAudioReason`) and `Core/GameEngine/Include/Common/AudioEventRTS.h`
//! (`AudioEventRTS`, the mutable per-request event the C++ manager plays from).

use std::sync::Arc;

use bitflags::bitflags;

use crate::event::{AudioEvent, PlayingWhich, TimeOfDay};

bitflags! {
    /// Subsystems an operation applies to, matching the upstream `AudioAffect` flags.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct AudioAffect: u32 {
        /// Two-dimensional sound effects.
        const SOUND = 0x1;
        /// Three-dimensional world sound effects.
        const SOUND_3D = 0x2;
        /// Music.
        const MUSIC = 0x4;
        /// Speech.
        const SPEECH = 0x8;
        /// Every subsystem.
        const ALL = Self::SOUND.bits() | Self::SOUND_3D.bits() | Self::MUSIC.bits() | Self::SPEECH.bits();
    }
}

bitflags! {
    /// Reasons audio may be muted, matching `AudioManager::MuteAudioReason`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct MuteReasons: u32 {
        /// The application window does not have focus.
        const WINDOW_FOCUS = 0x1;
    }
}

/// Volume group of a playing sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeType {
    /// Music volume.
    Music,
    /// Two-dimensional sound volume.
    Sound,
    /// Three-dimensional sound volume.
    Sound3D,
    /// Speech volume.
    Speech,
}

impl VolumeType {
    /// The [`AudioAffect`] flag this volume belongs to.
    #[must_use]
    pub fn affect(self) -> AudioAffect {
        match self {
            Self::Music => AudioAffect::MUSIC,
            Self::Sound => AudioAffect::SOUND,
            Self::Sound3D => AudioAffect::SOUND_3D,
            Self::Speech => AudioAffect::SPEECH,
        }
    }
}

/// How a listener relates to the object that produced a sound (`shouldPlayLocally`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Affiliation {
    /// The local player owns the object.
    #[default]
    Local,
    /// An ally of the local player owns the object.
    Ally,
    /// An enemy of the local player owns the object.
    Enemy,
    /// No player owns the object (world props, neutral structures).
    Neutral,
}

/// Listener state used for placement and audibility.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioListener {
    /// Eye position in world space.
    pub position: [f32; 3],
    /// Forward axis, normalized.
    pub forward: [f32; 3],
    /// Up axis, normalized.
    pub up: [f32; 3],
}

impl Default for AudioListener {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            forward: [1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
        }
    }
}

impl AudioListener {
    /// Right axis derived from forward and up.
    #[must_use]
    pub fn right(&self) -> [f32; 3] {
        cross(self.forward, self.up)
    }
}

pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn length(vector: [f32; 3]) -> f32 {
    dot(vector, vector).sqrt()
}

/// A request to play an audio event, mirroring `AudioEventRTS`'s mutable fields.
#[derive(Debug, Clone)]
pub struct AudioRequest {
    /// The event to play.
    pub event: Arc<AudioEvent>,
    /// Which part of the event's life to play.
    pub which: PlayingWhich,
    /// World position for 3-D playback; `None` plays in 2-D.
    pub position: Option<[f32; 3]>,
    /// Object that produced the sound, used for the "already playing" check.
    pub owner: Option<u32>,
    /// Owner's relation to the local player.
    pub affiliation: Affiliation,
    /// Whether the producing object is currently shrouded for the local player.
    pub shrouded: bool,
    /// Time-of-day bucket used to choose the sound list.
    pub time_of_day: TimeOfDay,
    /// Replaces the event volume when set (`adjustVolumeOfPlayingAudio`).
    pub volume_override: Option<f32>,
}

impl AudioRequest {
    /// Creates a 2-D request for `event`.
    #[must_use]
    pub fn new(event: Arc<AudioEvent>) -> Self {
        Self {
            event,
            which: PlayingWhich::Sound,
            position: None,
            owner: None,
            affiliation: Affiliation::Local,
            shrouded: false,
            time_of_day: TimeOfDay::Day,
            volume_override: None,
        }
    }

    /// Plays from a world position.
    #[must_use]
    pub fn at_position(mut self, position: [f32; 3]) -> Self {
        self.position = Some(position);
        self
    }

    /// Attributes the sound to an object.
    #[must_use]
    pub fn from_owner(mut self, owner: u32, affiliation: Affiliation) -> Self {
        self.owner = Some(owner);
        self.affiliation = affiliation;
        self
    }

    /// Marks the producing object as shrouded.
    #[must_use]
    pub fn shrouded(mut self, shrouded: bool) -> Self {
        self.shrouded = shrouded;
        self
    }

    /// Overrides the event volume.
    #[must_use]
    pub fn with_volume(mut self, volume: f32) -> Self {
        self.volume_override = Some(volume);
        self
    }
}
