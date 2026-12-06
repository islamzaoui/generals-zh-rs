//! Playback control operations: removal, stopping, pausing, and volume adjustment of live sounds.
//!
//! Ported from: `Core/GameEngine/Source/Common/Audio/GameAudio.cpp` (`removeAudioEvent`,
//! `killAudioEventImmediately`, `stopAudio`, `pauseAudio`, `resumeAudio`, `pauseAmbient`,
//! `adjustVolumeOfPlayingAudio`).
//!
//! These are part of [`crate::AudioManager`]; they need the manager's fields, so the `impl`
//! block lives in its own module to keep each file within the repository's length limit.

use std::sync::Arc;

use crate::event::{PlayingWhich, SoundTypes};
use crate::manager::{AudioHandle, AudioManager, affect_of};
use crate::mixer::{AudioMixer, MixerHandle};
use crate::types::{AudioAffect, AudioRequest};

impl<M: AudioMixer> AudioManager<M> {
    /// Removes a playing event, playing its decay sound first (`removeAudioEvent`).
    pub fn remove_event(&mut self, handle: AudioHandle) {
        self.pending.retain(|pending| pending.handle != handle);
        let Some(playing) = self.playing.remove(&handle) else {
            return;
        };
        if !playing.event.decay_sounds.is_empty() {
            let mut request = AudioRequest::new(Arc::clone(&playing.event));
            request.which = PlayingWhich::Decay;
            request.position = playing.position;
            request.owner = playing.owner;
            let _ = self.play(request);
        }
        self.mixer.stop(playing.mixer);
    }

    /// Stops a playing event immediately, without a decay sound
    /// (`killAudioEventImmediately`).
    pub fn kill_event(&mut self, handle: AudioHandle) {
        self.pending.retain(|pending| pending.handle != handle);
        if let Some(playing) = self.playing.remove(&handle) {
            self.mixer.stop(playing.mixer);
        }
    }

    /// Stops every handle in the affected subsystems.
    pub fn stop_audio(&mut self, which: AudioAffect) {
        self.pending
            .retain(|pending| !which.contains(affect_of(&pending.request.event)));
        let handles: Vec<AudioHandle> = self
            .playing
            .iter()
            .filter(|(_, playing)| which.contains(affect_of(&playing.event)))
            .map(|(handle, _)| *handle)
            .collect();
        for handle in handles {
            self.kill_event(handle);
        }
    }

    /// Pauses every handle in the affected subsystems.
    pub fn pause_audio(&mut self, which: AudioAffect) {
        let handles: Vec<MixerHandle> = self
            .playing
            .values()
            .filter(|playing| which.contains(affect_of(&playing.event)))
            .map(|playing| playing.mixer)
            .collect();
        for handle in handles {
            self.mixer.pause(handle);
        }
    }

    /// Resumes every handle in the affected subsystems.
    pub fn resume_audio(&mut self, which: AudioAffect) {
        let handles: Vec<MixerHandle> = self
            .playing
            .values()
            .filter(|playing| which.contains(affect_of(&playing.event)))
            .map(|playing| playing.mixer)
            .collect();
        for handle in handles {
            self.mixer.resume(handle);
        }
    }

    /// Pauses or resumes ambient world sounds (`pauseAmbient`).
    pub fn pause_ambient(&mut self, should_pause: bool) {
        if self.ambient_paused == should_pause {
            return;
        }
        self.ambient_paused = should_pause;
        let handles: Vec<MixerHandle> = self
            .playing
            .values()
            .filter(|playing| playing.event.sound_types.contains(SoundTypes::WORLD))
            .map(|playing| playing.mixer)
            .collect();
        for handle in handles {
            if should_pause {
                self.mixer.pause(handle);
            } else {
                self.mixer.resume(handle);
            }
        }
    }

    /// Changes the volume of every live instance of `name` (`adjustVolumeOfPlayingAudio`).
    pub fn adjust_volume_of_playing(&mut self, name: &str, volume: f32) {
        let entries: Vec<(MixerHandle, Arc<crate::event::AudioEvent>, Option<[f32; 3]>, Option<u32>)> =
            self.playing
                .values()
                .filter(|playing| playing.event.name == name)
                .map(|playing| {
                    (
                        playing.mixer,
                        Arc::clone(&playing.event),
                        playing.position,
                        playing.owner,
                    )
                })
                .collect();
        for (handle, event, position, owner) in entries {
            let mut request = AudioRequest::new(Arc::clone(&event));
            request.position = position;
            request.owner = owner;
            let scaled = volume.clamp(0.0, 1.0) * self.group_volume_for(&event, &request);
            self.mixer.set_volume(handle, scaled);
        }
    }

}
