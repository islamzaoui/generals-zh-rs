//! Audibility and preemption policy.
//!
//! Ported from: `Core/GameEngine/Source/Common/Audio/GameAudio.cpp` (`AudioManager::shouldPlayLocally`)
//! and `Core/GameEngineDevice/Source/MilesAudioDevice/MilesAudioManager.cpp`
//! (`doesViolateLimit`, `isPlayingLowerPriority`, `isPlayingAlready`, `isObjectPlayingVoice`,
//! `killLowestPrioritySoundImmediately`).
//!
//! These rules decide whether a request reaches the mixer at all, so they are kept separate from
//! the registry and playback lifecycle and are exercised directly by the tests.

use crate::event::{AudioEvent, AudioPriority, SoundTypes};
use crate::manager::{AudioHandle, AudioManager};
use crate::types::{Affiliation, AudioRequest};

impl<M: crate::AudioMixer> AudioManager<M> {
    /// Whether `event` would exceed its `Limit` right now (`doesViolateLimit`).
    #[must_use]
    pub fn does_violate_limit(&self, event: &AudioEvent) -> bool {
        event.limit > 0
            && u32::try_from(self.count_playing_event(&event.name)).unwrap_or(u32::MAX)
                >= event.limit
    }

    /// Whether a lower-priority sound of the same category is playing (`isPlayingLowerPriority`).
    #[must_use]
    pub fn is_playing_lower_priority(&self, event: &AudioEvent) -> bool {
        self.playing.values().any(|playing| {
            playing.event.priority < event.priority
                && playing.event.sound_type == event.sound_type
                && playing.event.priority < AudioPriority::Critical
        })
    }

    /// Whether the same event from the same owner is already playing (`isPlayingAlready`).
    #[must_use]
    pub fn is_playing_already(&self, request: &AudioRequest) -> bool {
        self.playing.values().any(|playing| {
            playing.event.name == request.event.name
                && playing.owner == request.owner
                && playing.which == request.which
        })
    }

    /// Whether the object already has a voice line playing (`isObjectPlayingVoice`).
    #[must_use]
    pub fn is_object_playing_voice(&self, owner: u32) -> bool {
        self.playing.values().any(|playing| {
            playing.owner == Some(owner) && playing.event.sound_types.contains(SoundTypes::VOICE)
        })
    }

    /// Kills the lowest-priority live sound of another event, which the device pool needs when it
    /// has no free sample slot (`killLowestPrioritySoundImmediately`).
    pub fn preempt_lowest_priority(&mut self, event: &AudioEvent) -> bool {
        let victim = self
            .playing
            .iter()
            .filter(|(_, playing)| {
                playing.event.name != event.name && playing.event.priority < event.priority
            })
            .min_by_key(|(handle, playing)| (playing.event.priority.rank(), handle.0))
            .map(|(handle, _)| *handle);
        victim.is_some_and(|handle| {
            self.kill_event(handle);
            true
        })
    }

    /// `shouldPlayLocally`: audibility classes plus the shroud rule.
    #[must_use]
    pub fn should_play_locally(&self, request: &AudioRequest) -> bool {
        let types = request.event.sound_types;
        if types.is_empty() || types.intersects(SoundTypes::UI | SoundTypes::GLOBAL) {
            return true;
        }
        if request.shrouded && types.contains(SoundTypes::SHROUDED) {
            return false;
        }
        if types.contains(SoundTypes::EVERYONE) {
            return true;
        }
        let audible_to_owner = match request.affiliation {
            Affiliation::Local => true,
            Affiliation::Ally => types.contains(SoundTypes::ALLIES),
            Affiliation::Enemy => types.contains(SoundTypes::ENEMIES),
            Affiliation::Neutral => false,
        };
        if types.contains(SoundTypes::PLAYER) {
            return request.affiliation == Affiliation::Local || audible_to_owner;
        }
        if types.contains(SoundTypes::VOICE) {
            return audible_to_owner;
        }
        audible_to_owner || types.contains(SoundTypes::WORLD)
    }

    /// Handle of the oldest live instance of `event`, used by the limit rule.
    #[must_use]
    pub fn oldest_instance(&self, event: &AudioEvent) -> Option<AudioHandle> {
        self.playing
            .iter()
            .filter(|(_, playing)| playing.event.name == event.name)
            .map(|(handle, _)| *handle)
            .next()
    }
}
