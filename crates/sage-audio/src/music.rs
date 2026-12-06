//! Music rotation and completion tracking.
//!
//! Ported from: `Core/GameEngine/Source/Common/Audio/GameAudio.cpp` (`AudioManager::addTrackName`,
//! `nextTrackName`, `prevTrackName`) and the `MusicManager` queries the shell drives
//! (`MilesAudioManager::nextMusicTrack`, `prevMusicTrack`, `isMusicPlaying`,
//! `hasMusicTrackCompleted`).

use crate::AudioError;
use crate::event::AudioType;
use crate::manager::AudioManager;
use crate::mixer::{AudioMixer, MixerHandle};
use crate::types::VolumeType;

impl<M: AudioMixer> AudioManager<M> {
    /// Adds a music track to the rotation (`addTrackName`).
    pub fn add_music_track(&mut self, track: impl Into<String>) {
        self.music_tracks.push(track.into());
    }

    /// Music tracks in rotation order.
    #[must_use]
    pub fn music_tracks(&self) -> &[String] {
        &self.music_tracks
    }

    /// The music track currently selected, if any.
    #[must_use]
    pub fn current_music_track(&self) -> Option<&str> {
        self.current_track
            .and_then(|index| self.music_tracks.get(index))
            .map(String::as_str)
    }

    /// Selects and returns the next music track, wrapping at the end.
    pub fn next_music_track(&mut self) -> Option<String> {
        if self.music_tracks.is_empty() {
            return None;
        }
        let next = match self.current_track {
            Some(index) => (index + 1) % self.music_tracks.len(),
            None => 0,
        };
        self.current_track = Some(next);
        self.music_tracks.get(next).cloned()
    }

    /// Selects and returns the previous music track, wrapping at the start.
    pub fn previous_music_track(&mut self) -> Option<String> {
        if self.music_tracks.is_empty() {
            return None;
        }
        let previous = match self.current_track {
            Some(index) => (index + self.music_tracks.len() - 1) % self.music_tracks.len(),
            None => self.music_tracks.len() - 1,
        };
        self.current_track = Some(previous);
        self.music_tracks.get(previous).cloned()
    }

    /// Whether any music event is currently playing (`isMusicPlaying`).
    #[must_use]
    pub fn is_music_playing(&self) -> bool {
        self.playing
            .values()
            .any(|playing| playing.category == AudioType::Music)
    }

    /// How many times `track` has finished since startup.
    #[must_use]
    pub fn completed_plays(&self, track: &str) -> u32 {
        self.completed_music.get(track).copied().unwrap_or(0)
    }

    /// Whether `track` finished at least `times` times (`hasMusicTrackCompleted`).
    #[must_use]
    pub fn has_music_track_completed(&self, track: &str, times: u32) -> bool {
        self.completed_plays(track) >= times
    }

    /// Plays one decoded PCM chunk (movie audio) at the speech volume layer. While muted,
    /// fully paused, or the speech layer is switched off the chunk is dropped, matching the
    /// gated event starts; returns the mixer handle when playback started.
    ///
    /// # Errors
    ///
    /// Returns [`AudioError`] when the PCM format is unusable or the backend refuses it.
    pub fn play_pcm(
        &mut self,
        samples: &[i16],
        sample_rate: u32,
        channels: u16,
    ) -> Result<Option<MixerHandle>, AudioError> {
        if self.starts_blocked() || !self.layer_on(VolumeType::Speech) {
            return Ok(None);
        }
        let volume =
            self.volume(VolumeType::Speech) * self.script_volume_for(VolumeType::Speech);
        self.mixer.play_pcm(samples, sample_rate, channels, volume).map(Some)
    }
}
