//! Audio event definitions, priorities, and the request/selection rules.
//!
//! Ported from: `Core/GameEngine/Include/Common/AudioEventInfo.h` (`AudioEventInfo`,
//! `AudioType`, `AudioPriority`, `SoundType`, `AudioControl`) and
//! `Core/GameEngine/Source/Common/Audio/AudioEventRTS.cpp` for the per-request selection rules
//! (`AudioEventRTS::getFilename`, `getDelay`, `getPitchShift`, `getVolume`).
//!
//! The INI half of these definitions is `game-logic`'s `AudioEvent` table
//! (`crates/game-logic/src/ini/tables/audio_event.rs`); this module is the runtime view the mixer
//! consumes, so `generals-zh` converts one into the other once at startup.

use bitflags::bitflags;

/// Sound category, mapping to the upstream `AudioType` enum in `AudioEventInfo.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioType {
    /// Music track playback.
    Music,
    /// Streaming playback (long voice/ambient tracks).
    Streaming,
    /// An in-memory sound effect.
    SoundEffect,
}

impl AudioType {
    /// Resolves the upstream `AT_*` name.
    #[must_use]
    pub fn from_token(token: &str) -> Option<Self> {
        let value = match token.to_ascii_lowercase().as_str() {
            "music" | "at_music" => Self::Music,
            "streaming" | "at_streaming" => Self::Streaming,
            "soundeffect" | "at_soundeffect" => Self::SoundEffect,
            _ => return None,
        };
        Some(value)
    }
}

/// Playback priority, mapping to the upstream `AudioPriority` enum in `AudioEventInfo.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioPriority {
    /// Background ambience.
    Lowest,
    /// Low-priority world sounds.
    Low,
    /// Default priority.
    Normal,
    /// Important feedback.
    High,
    /// Voice and critical cues; never preempted.
    Critical,
}

impl AudioPriority {
    /// Every priority, ascending as upstream declares `AP_LOWEST` .. `AP_CRITICAL`.
    pub const ALL: [Self; 5] = [
        Self::Lowest,
        Self::Low,
        Self::Normal,
        Self::High,
        Self::Critical,
    ];

    /// Resolves the `theAudioPriorityNames` token.
    #[must_use]
    pub fn from_token(token: &str) -> Option<Self> {
        let value = match token.to_ascii_lowercase().as_str() {
            "lowest" | "ap_lowest" => Self::Lowest,
            "low" | "ap_low" => Self::Low,
            "normal" | "ap_normal" => Self::Normal,
            "high" | "ap_high" => Self::High,
            "critical" | "ap_critical" => Self::Critical,
            _ => return None,
        };
        Some(value)
    }

    /// Numeric rank, matching the upstream enum order.
    #[must_use]
    pub fn rank(self) -> u8 {
        match self {
            Self::Lowest => 0,
            Self::Low => 1,
            Self::Normal => 2,
            Self::High => 3,
            Self::Critical => 4,
        }
    }
}

bitflags! {
    /// Audibility classes, matching the upstream `SoundType` bit flags.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct SoundTypes: u32 {
        /// User-interface feedback; always audible.
        const UI = 0x0001;
        /// A sound in the world.
        const WORLD = 0x0002;
        /// A sound played from inside shroud.
        const SHROUDED = 0x0004;
        /// Globally audible.
        const GLOBAL = 0x0008;
        /// Speech.
        const VOICE = 0x0010;
        /// Only the owner hears it.
        const PLAYER = 0x0020;
        /// Allies of the owner hear it.
        const ALLIES = 0x0040;
        /// Enemies of the owner hear it.
        const ENEMIES = 0x0080;
        /// Every player hears it.
        const EVERYONE = 0x0100;
    }
}

impl SoundTypes {
    /// Parses the `theSoundTypeNames` tokens of an INI `Type =` line.
    #[must_use]
    pub fn from_tokens(tokens: &[String]) -> Option<Self> {
        let mut types = Self::empty();
        for token in tokens {
            let flag = match token.to_ascii_lowercase().as_str() {
                "ui" => Self::UI,
                "world" => Self::WORLD,
                "shrouded" => Self::SHROUDED,
                "global" => Self::GLOBAL,
                "voice" => Self::VOICE,
                "player" => Self::PLAYER,
                "allies" => Self::ALLIES,
                "enemies" => Self::ENEMIES,
                "everyone" => Self::EVERYONE,
                _ => return None,
            };
            types |= flag;
        }
        Some(types)
    }
}

bitflags! {
    /// Playback controls, matching the upstream `AudioControl` bit flags.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct AudioControls: u32 {
        /// Loop the sound.
        const LOOP = 0x0001;
        /// Pick a random sound from the list.
        const RANDOM = 0x0002;
        /// Play every sound in the list.
        const ALL = 0x0004;
        /// Apply the configured start delay.
        const POST_DELAY = 0x0008;
        /// Interrupt a sound already playing from the same event.
        const INTERRUPT = 0x0010;
    }
}

impl AudioControls {
    /// Parses the `theAudioControlNames` tokens of an INI `Control =` line.
    #[must_use]
    pub fn from_tokens(tokens: &[String]) -> Option<Self> {
        let mut controls = Self::empty();
        for token in tokens {
            let flag = match token.to_ascii_lowercase().as_str() {
                "loop" => Self::LOOP,
                "random" => Self::RANDOM,
                "all" => Self::ALL,
                "postdelay" | "post_delay" => Self::POST_DELAY,
                "interrupt" => Self::INTERRUPT,
                _ => return None,
            };
            controls |= flag;
        }
        Some(controls)
    }
}

/// Which part of an event's life a sound belongs to (`PlayingWhich` in `MilesAudioManager.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayingWhich {
    /// The attack sound played when the event starts.
    #[default]
    Sound,
    /// The attack variant.
    Attack,
    /// The decay sound played when the event is removed.
    Decay,
}

/// Time-of-day bucket used to pick the `Sounds*` list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeOfDay {
    /// Dawn.
    Morning,
    /// Daytime, the default list.
    #[default]
    Day,
    /// Dusk.
    Evening,
    /// Night.
    Night,
}

/// One runtime audio event, the Rust view of `AudioEventInfo`.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioEvent {
    /// Event name, the key of the upstream `m_allAudioEventInfo` hash.
    pub name: String,
    /// Single sound file (`Filename`), used by music and streaming events.
    pub filename: String,
    /// Desired volume multiplier.
    pub volume: f32,
    /// Random volume jitter applied per instance.
    pub volume_shift: f32,
    /// Lower clamp applied after jitter.
    pub min_volume: f32,
    /// Lowest pitch multiplier.
    pub pitch_shift_min: f32,
    /// Highest pitch multiplier.
    pub pitch_shift_max: f32,
    /// Earliest start delay in milliseconds.
    pub delay_min_ms: u32,
    /// Latest start delay in milliseconds.
    pub delay_max_ms: u32,
    /// Maximum simultaneous instances; `0` means unlimited.
    pub limit: u32,
    /// Times to repeat a looping sound; `0` with [`AudioControls::LOOP`] means forever.
    pub loop_count: u32,
    /// Playback priority.
    pub priority: AudioPriority,
    /// Audibility classes.
    pub sound_types: SoundTypes,
    /// Playback controls.
    pub controls: AudioControls,
    /// Default sound list.
    pub sounds: Vec<String>,
    /// Morning sound list.
    pub sounds_morning: Vec<String>,
    /// Evening sound list.
    pub sounds_evening: Vec<String>,
    /// Night sound list.
    pub sounds_night: Vec<String>,
    /// Attack sound list.
    pub attack_sounds: Vec<String>,
    /// Decay sound list.
    pub decay_sounds: Vec<String>,
    /// Low-pass cutoff as a fraction of the sample rate.
    pub low_pass_frequency: f32,
    /// Distance below which the sound plays at full volume.
    pub min_distance: f32,
    /// Distance at which the sound is muted.
    pub max_distance: f32,
    /// Sound category.
    pub sound_type: AudioType,
    /// Defined only for the current level (`DynamicAudioEventInfo`); deleted with the level.
    pub level_specific: bool,
}

impl AudioEvent {
    /// Builds an event with the upstream `AudioEventInfo` defaults.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            filename: String::new(),
            volume: 1.0,
            volume_shift: 0.0,
            min_volume: 0.0,
            pitch_shift_min: 1.0,
            pitch_shift_max: 1.0,
            delay_min_ms: 0,
            delay_max_ms: 0,
            limit: 0,
            loop_count: 0,
            priority: AudioPriority::Normal,
            sound_types: SoundTypes::empty(),
            controls: AudioControls::empty(),
            sounds: Vec::new(),
            sounds_morning: Vec::new(),
            sounds_evening: Vec::new(),
            sounds_night: Vec::new(),
            attack_sounds: Vec::new(),
            decay_sounds: Vec::new(),
            low_pass_frequency: 1.0,
            min_distance: 0.0,
            max_distance: 0.0,
            sound_type: AudioType::SoundEffect,
            level_specific: false,
        }
    }

    /// `AudioEventInfo::isLevelSpecific`: the event exists only on the current level and is
    /// removed when the level ends (`AudioManager::removeLevelSpecificAudioEventInfos`).
    #[must_use]
    pub fn is_level_specific(&self) -> bool {
        self.level_specific
    }

    /// `AudioEventInfo::isPermanentSound`: a looping event that never ends on its own.
    #[must_use]
    pub fn is_permanent_sound(&self) -> bool {
        self.controls.contains(AudioControls::LOOP) && self.loop_count == 0
    }

    /// The sound list for a playing which and time of day, as upstream `AudioEventRTS` chooses it.
    #[must_use]
    pub fn sound_list(&self, which: PlayingWhich, time_of_day: TimeOfDay) -> &[String] {
        match which {
            PlayingWhich::Attack => &self.attack_sounds,
            PlayingWhich::Decay => &self.decay_sounds,
            PlayingWhich::Sound => match time_of_day {
                TimeOfDay::Morning if !self.sounds_morning.is_empty() => &self.sounds_morning,
                TimeOfDay::Evening if !self.sounds_evening.is_empty() => &self.sounds_evening,
                TimeOfDay::Night if !self.sounds_night.is_empty() => &self.sounds_night,
                _ => &self.sounds,
            },
        }
    }

    /// Picks the sound file for `which`, falling back to `Filename` when the list is empty.
    #[must_use]
    pub fn select_sound(
        &self,
        which: PlayingWhich,
        time_of_day: TimeOfDay,
        random: &mut AudioRandom,
    ) -> Option<&str> {
        let list = self.sound_list(which, time_of_day);
        if let Some(index) = random_index(list.len(), random) {
            return list.get(index).map(String::as_str);
        }
        (!self.filename.is_empty()).then_some(self.filename.as_str())
    }

    /// Volume for this event before distance attenuation.
    ///
    /// Upstream `AudioEventRTS::getVolume` scales by the random shift and clamps at `m_minVolume`.
    #[must_use]
    pub fn base_volume(&self, random: &mut AudioRandom) -> f32 {
        let shift = if self.volume_shift <= 0.0 {
            0.0
        } else {
            random.range(0.0, self.volume_shift)
        };
        (self.volume - shift).max(self.min_volume).max(0.0)
    }

    /// Pitch multiplier for this instance.
    #[must_use]
    pub fn pitch(&self, random: &mut AudioRandom) -> f32 {
        if self.pitch_shift_max <= self.pitch_shift_min {
            return self.pitch_shift_min.max(0.01);
        }
        random
            .range(self.pitch_shift_min, self.pitch_shift_max)
            .max(0.01)
    }
}

fn random_index(length: usize, random: &mut AudioRandom) -> Option<usize> {
    if length == 0 {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let scaled = random.next_f32() * length as f32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let index = scaled as usize;
    Some(index.min(length - 1))
}

/// Small deterministic generator for audio jitter.
///
/// Audio variation does not touch simulation state, but a fixed generator keeps the port's
/// behaviour reproducible from a seed, which tests rely on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioRandom {
    state: u64,
}

impl AudioRandom {
    /// Creates a generator from a seed; `0` is remapped so the sequence cannot stall.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x2545_F491_4F6C_DD1D
            } else {
                seed
            },
        }
    }

    /// Next value in `0.0..1.0`.
    pub fn next_f32(&mut self) -> f32 {
        // SplitMix64 step; the top 24 bits map exactly onto an f32 mantissa.
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let bits = (z ^ (z >> 31)) >> 40;
        #[allow(clippy::cast_precision_loss)]
        let value = bits as f32 / 16_777_216.0;
        value
    }

    /// Next value in `low..high`; returns `low` for an empty or inverted range.
    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        if high <= low {
            return low;
        }
        low + (high - low) * self.next_f32()
    }
}

impl Default for AudioRandom {
    fn default() -> Self {
        Self::new(0x5EED_1234_5678_9ABC)
    }
}
