//! Playback lifecycle: starting, looping, retiring, and delayed requests.
//!
//! Ported from: `Core/GameEngineDevice/Source/MilesAudioDevice/MilesAudioManager.cpp`
//! (`playAudioEvent`, `processRequestList`, `processPlayingList`, `startNextLoop`,
//! `releasePlayingAudio`, `getEffectiveVolume`, `setDeviceListenerPosition`, `adjustPlayingVolume`)
//! and `Core/GameEngine/Source/Common/Audio/AudioRequest.cpp` (`shouldProcessRequestThisFrame`).
//!
//! These are the private halves of [`crate::AudioManager`]; they need the manager's fields, so the
//! `impl` block lives in its own module to keep each file within the repository's length limit.

use std::sync::Arc;
use std::time::Duration;

use crate::AudioError;
use crate::event::{AudioControls, AudioEvent, AudioType, PlayingWhich, SoundTypes};
use crate::manager::{AudioHandle, AudioManager};
use crate::mixer::{MixSettings, MixerHandle};
use crate::types::{AudioRequest, VolumeType, length};

/// The volume subsystem a request is billed to (`MilesAudioManager::getEffectiveVolume`):
/// music to music, streaming and voice to speech, positional effects to 3-D, the rest to sound.
pub(crate) fn volume_type_for(event: &AudioEvent, positional: bool) -> VolumeType {
    match event.sound_type {
        AudioType::Music => VolumeType::Music,
        AudioType::Streaming => VolumeType::Speech,
        AudioType::SoundEffect => {
            if event.sound_types.contains(SoundTypes::VOICE) {
                VolumeType::Speech
            } else if positional {
                VolumeType::Sound3D
            } else {
                VolumeType::Sound
            }
        }
    }
}

/// Whether the request plays positionally in the world (`AudioEventRTS::isPositionalAudio`):
/// a world position was supplied, or a world-typed event was attributed to an object.
pub(crate) fn is_positional(event: &AudioEvent, request: &AudioRequest) -> bool {
    request.position.is_some()
        || (request.owner.is_some() && event.sound_types.contains(SoundTypes::WORLD))
}

/// A live sound.
pub(crate) struct PlayingAudio {
    pub(crate) event: Arc<AudioEvent>,
    pub(crate) which: PlayingWhich,
    pub(crate) position: Option<[f32; 3]>,
    pub(crate) owner: Option<u32>,
    pub(crate) mixer: MixerHandle,
    pub(crate) pitch: f32,
    pub(crate) volume: f32,
    pub(crate) category: AudioType,
    pub(crate) loops_left: Option<u32>,
}

/// A request waiting on the event's start delay.
pub(crate) struct PendingRequest {
    pub(crate) handle: AudioHandle,
    pub(crate) request: AudioRequest,
    pub(crate) remaining_ms: f32,
}

impl<M: crate::AudioMixer> AudioManager<M> {
    pub(crate) fn advance_pending(&mut self, elapsed: Duration) {
        // While muted or fully paused, delayed requests keep waiting instead of starting
        // silent (upstream mute zeroes the system volumes for their whole delay).
        if self.pending.is_empty() || self.starts_blocked() {
            return;
        }
        let elapsed_ms = elapsed.as_secs_f32() * 1000.0;
        let mut ready = Vec::new();
        for pending in &mut self.pending {
            pending.remaining_ms -= elapsed_ms;
        }
        let mut index = 0;
        while index < self.pending.len() {
            if self.pending[index].remaining_ms <= 0.0 {
                let pending = self.pending.remove(index);
                ready.push((pending.handle, pending.request));
            } else {
                index += 1;
            }
        }
        for (handle, request) in ready {
            let _ = self.start(handle, &request);
        }
    }

    pub(crate) fn retire_finished(&mut self) {
        let finished: Vec<AudioHandle> = self
            .playing
            .iter()
            .filter(|(_, playing)| self.mixer.is_finished(playing.mixer))
            .map(|(handle, _)| *handle)
            .collect();
        for handle in finished {
            let Some(playing) = self.playing.remove(&handle) else {
                continue;
            };
            if playing.event.controls.contains(AudioControls::LOOP) {
                match playing.loops_left {
                    None => {
                        self.restart_loop(handle, &playing, None);
                        continue;
                    }
                    Some(remaining) if remaining > 0 => {
                        self.restart_loop(handle, &playing, Some(remaining - 1));
                        continue;
                    }
                    Some(_) => {}
                }
            }
            if playing.event.sound_type == AudioType::Music {
                *self
                    .completed_music
                    .entry(playing.event.name.clone())
                    .or_insert(0) += 1;
            }
        }
    }

    fn restart_loop(
        &mut self,
        handle: AudioHandle,
        playing: &PlayingAudio,
        remaining: Option<u32>,
    ) {
        let mut request = AudioRequest::new(Arc::clone(&playing.event));
        request.which = playing.which;
        request.position = playing.position;
        request.owner = playing.owner;
        match self.start(handle, &request) {
            Ok(()) => {
                if let Some(entry) = self.playing.get_mut(&handle) {
                    entry.loops_left = remaining;
                }
            }
            Err(_) => {
                self.playing.remove(&handle);
            }
        }
    }

    pub(crate) fn start(
        &mut self,
        handle: AudioHandle,
        request: &AudioRequest,
    ) -> Result<(), AudioError> {
        let Some(sound) =
            request
                .event
                .select_sound(request.which, request.time_of_day, &mut self.random)
        else {
            return Ok(());
        };
        let Some(clip) = self.clips.get(sound).cloned() else {
            self.missing_clips += 1;
            return Ok(());
        };

        // An event disabled while its request was queued never starts.
        if self.audio_event_volume_override(&request.event.name) == Some(0.0)
            && request.volume_override.is_none()
        {
            return Ok(());
        }
        let position = request.position;
        let base = request
            .volume_override
            .or_else(|| self.audio_event_volume_override(&request.event.name))
            .unwrap_or_else(|| request.event.base_volume(&mut self.random));
        let mut volume = base * self.attenuation(request, position);
        volume *= self.group_volume_for(&request.event, request);
        if position.is_some() {
            volume *= self.zoom_volume;
        }
        let settings = MixSettings {
            volume: volume.clamp(0.0, 1.0),
            pan: self.pan(position),
            pitch: request.event.pitch(&mut self.random),
            category: request.event.sound_type,
        };
        let mixer = self.mixer.play(&clip, settings)?;
        // `loop_count == 0` with the LOOP control is the upstream "permanent sound" case: it
        // restarts forever. A non-looping event stores `Some(0)` and never restarts.
        let loops_left = if request.event.controls.contains(AudioControls::LOOP) {
            if request.event.loop_count == 0 {
                None
            } else {
                Some(request.event.loop_count - 1)
            }
        } else {
            Some(0)
        };
        self.playing.insert(
            handle,
            PlayingAudio {
                event: Arc::clone(&request.event),
                which: request.which,
                position,
                owner: request.owner,
                mixer,
                pitch: settings.pitch,
                volume: settings.volume,
                category: request.event.sound_type,
                loops_left,
            },
        );
        Ok(())
    }

    pub(crate) fn request_delay(&mut self, event: &AudioEvent) -> f32 {
        if !event.controls.contains(AudioControls::POST_DELAY) || event.delay_max_ms == 0 {
            return 0.0;
        }
        // Delays are millisecond counts well below 2^24, so the conversion is exact.
        #[allow(clippy::cast_precision_loss)]
        let low = event.delay_min_ms as f32;
        #[allow(clippy::cast_precision_loss)]
        let high = event.delay_max_ms.max(event.delay_min_ms) as f32;
        self.random.range(low, high)
    }

    /// Effective group volume for one request: the upstream system volume times the script
    /// volume layer for the same subsystem (`AudioManager::setVolume` /
    /// `MilesAudioManager::getEffectiveVolume`). Music uses the music layer, streaming and
    /// voice use speech, positional sound effects use the 3-D layer, and every other sound
    /// effect uses the plain sound layer.
    pub(crate) fn group_volume_for(
        &self,
        event: &AudioEvent,
        request: &AudioRequest,
    ) -> f32 {
        let volume_type = volume_type_for(event, is_positional(event, request));
        self.volume(volume_type) * self.script_volume_for(volume_type)
    }


    fn attenuation(&self, request: &AudioRequest, position: Option<[f32; 3]>) -> f32 {
        let Some(position) = position else {
            return 1.0;
        };
        let distance = length([
            position[0] - self.listener.position[0],
            position[1] - self.listener.position[1],
            position[2] - self.listener.position[2],
        ]);
        let max_distance = request.event.max_distance;
        if max_distance <= 0.0 || distance <= request.event.min_distance {
            return 1.0;
        }
        if distance >= max_distance {
            return 0.0;
        }
        let span = (max_distance - request.event.min_distance).max(f32::EPSILON);
        1.0 - ((distance - request.event.min_distance) / span)
    }

    fn pan(&self, position: Option<[f32; 3]>) -> f32 {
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

    pub(crate) fn allocate_handle(&mut self) -> AudioHandle {
        let handle = AudioHandle(self.next_handle);
        self.next_handle += 1;
        handle
    }

    /// Kills the oldest lowest-priority instance of `event` so a new one fits the event's limit
    /// (`MilesAudioManager::findLowestPrioritySound` + `killLowestPrioritySoundImmediately`).
    pub(crate) fn kill_lowest_priority(&mut self, event: &AudioEvent) -> bool {
        let victim = self
            .playing
            .iter()
            .filter(|(_, playing)| playing.event.name == event.name)
            .min_by_key(|(handle, playing)| (playing.event.priority.rank(), handle.0))
            .map(|(handle, _)| *handle);
        victim.is_some_and(|handle| {
            self.kill_event(handle);
            true
        })
    }
}
