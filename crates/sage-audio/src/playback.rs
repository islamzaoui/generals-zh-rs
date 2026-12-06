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

/// One portion of a chained event (`PortionToPlay` in `AudioEventRTS.h`): the attack sound
/// leads, the main sound list follows, and the decay sound closes an event that finishes
/// naturally. Explicit attack/decay requests skip the chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Portion {
    Attack,
    Sound,
    Decay,
}

impl Portion {
    fn which(self) -> PlayingWhich {
        match self {
            Portion::Attack => PlayingWhich::Attack,
            Portion::Sound => PlayingWhich::Sound,
            Portion::Decay => PlayingWhich::Decay,
        }
    }
}

/// Per-event sound-selection state (`m_playingAudioIndex` on the upstream event copy).
#[derive(Debug, Default)]
pub(crate) struct SelectionState {
    /// Next round-robin index; the first pick is index 0 (`++m_playingAudioIndex` from -1).
    pub(crate) round_robin: usize,
    /// Last random pick, which the next random pick must not repeat.
    pub(crate) last_random: Option<usize>,
}

/// A live sound.
#[derive(Clone)]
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
    /// Portion of the chain currently sounding.
    pub(crate) portion: Portion,
    /// True when the caller asked for one portion explicitly (attack/decay), so no
    /// automatic attack→sound→decay chaining applies.
    pub(crate) explicit: bool,
    /// Index of the next sound when the `ALL` control walks the list one portion at a time.
    pub(crate) all_next: usize,
    /// The originating request, reused to start the next portion.
    pub(crate) chain_request: AudioRequest,
}

impl PlayingAudio {
    /// Length of the main sound list this chain walks (the `AC_ALL` bound).
    pub(crate) fn chain_len(&self) -> usize {
        self.event
            .sound_list(PlayingWhich::Sound, self.chain_request.time_of_day)
            .len()
    }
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
            // Looping restarts the sound portion while repeats remain
            // (`notifyOfAudioCompletion` loops before advancing the portion); an `ALL`
            // event instead walks its list, so looping never pre-empts the walk.
            let all_in_progress = playing.event.controls.contains(AudioControls::ALL)
                && playing.portion == Portion::Sound
                && playing.all_next < playing.chain_len();
            if playing.event.controls.contains(AudioControls::LOOP) && !all_in_progress {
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
            if !playing.explicit && self.advance_chain(handle, &playing) {
                continue;
            }
            if playing.event.sound_type == AudioType::Music {
                *self
                    .completed_music
                    .entry(playing.event.name.clone())
                    .or_insert(0) += 1;
            }
        }
    }

    /// Moves a finished chained event to its next portion (attack → sound(s) → decay),
    /// skipping portions whose clip is not mounted. Returns whether a portion started.
    fn advance_chain(&mut self, handle: AudioHandle, playing: &PlayingAudio) -> bool {
        let request = &playing.chain_request;
        let next = match playing.portion {
            Portion::Attack => Some((Portion::Sound, 0)),
            Portion::Sound => {
                if playing.event.controls.contains(AudioControls::ALL)
                    && playing.all_next < playing.chain_len()
                {
                    Some((Portion::Sound, playing.all_next))
                } else if !playing.event.decay_sounds.is_empty() {
                    Some((Portion::Decay, 0))
                } else {
                    None
                }
            }
            Portion::Decay => None,
        };
        let Some((portion, all_next)) = next else {
            return false;
        };
        // A missing clip simply skips ahead through the remaining portions.
        match self.begin_portion(handle, request, portion, all_next, false) {
            Ok(true) => true,
            Ok(false) => {
                let mut skipped = playing.clone();
                skipped.portion = portion;
                skipped.which = portion.which();
                skipped.all_next = all_next;
                skipped.explicit = false;
                self.advance_chain(handle, &skipped)
            }
            Err(_) => false,
        }
    }

    fn restart_loop(
        &mut self,
        handle: AudioHandle,
        playing: &PlayingAudio,
        remaining: Option<u32>,
    ) {
        match self.begin_portion(
            handle,
            &playing.chain_request,
            playing.portion,
            playing.all_next,
            playing.explicit,
        ) {
            Ok(true) => {
                if let Some(entry) = self.playing.get_mut(&handle) {
                    entry.loops_left = remaining;
                }
            }
            _ => {
                self.playing.remove(&handle);
            }
        }
    }

    pub(crate) fn start(
        &mut self,
        handle: AudioHandle,
        request: &AudioRequest,
    ) -> Result<(), AudioError> {
        // An event disabled while its request was queued never starts.
        if self.audio_event_volume_override(&request.event.name) == Some(0.0)
            && request.volume_override.is_none()
        {
            return Ok(());
        }
        // A plain sound request chains attack → sound(s) → decay
        // (`generatePlayInfo`/`advanceNextPlayPortion`); explicit attack/decay requests
        // play that single portion. Music and streaming events have no attack portion.
        let (portion, explicit) = match request.which {
            PlayingWhich::Attack => (Portion::Attack, true),
            PlayingWhich::Decay => (Portion::Decay, true),
            PlayingWhich::Sound => {
                if request.event.sound_type == AudioType::SoundEffect
                    && !request.event.attack_sounds.is_empty()
                {
                    (Portion::Attack, false)
                } else {
                    (Portion::Sound, false)
                }
            }
        };
        let mut current = portion;
        let mut all_next = 0;
        loop {
            match self.begin_portion(handle, request, current, all_next, explicit)? {
                true => return Ok(()),
                false => {
                    // Missing clip or empty list: skip to the next portion, if any.
                    let step = match current {
                        Portion::Attack => Some(Portion::Sound),
                        Portion::Sound => {
                            if !explicit && !request.event.decay_sounds.is_empty() {
                                Some(Portion::Decay)
                            } else {
                                None
                            }
                        }
                        Portion::Decay => None,
                    };
                    let Some(next) = step else {
                        return Ok(());
                    };
                    current = next;
                    all_next = 0;
                }
            }
        }
    }

    /// Starts one portion of `request` under `handle`; `Ok(false)` when the portion has no
    /// mounted clip (the caller then skips ahead).
    fn begin_portion(
        &mut self,
        handle: AudioHandle,
        request: &AudioRequest,
        portion: Portion,
        all_next: usize,
        explicit: bool,
    ) -> Result<bool, AudioError> {
        let event = &request.event;
        let (sound, next_all) = match portion {
            Portion::Attack => match self.pick_uniform(event.attack_sounds.len()) {
                Some(index) => (event.attack_sounds[index].clone(), 0),
                None => return Ok(false),
            },
            Portion::Decay => match self.pick_uniform(event.decay_sounds.len()) {
                Some(index) => (event.decay_sounds[index].clone(), 0),
                None => return Ok(false),
            },
            Portion::Sound => {
                let list = event.sound_list(PlayingWhich::Sound, request.time_of_day);
                if event.controls.contains(AudioControls::ALL) && !list.is_empty() {
                    let name = list.get(all_next).cloned();
                    match name {
                        Some(name) => (name, all_next + 1),
                        None => return Ok(false),
                    }
                } else if let Some(index) = self.next_selection_index(event, request.time_of_day, list.len()) {
                    (list[index].clone(), 0)
                } else if !event.filename.is_empty() {
                    (event.filename.clone(), 0)
                } else {
                    return Ok(false);
                }
            }
        };
        let Some(clip) = self.clips.get(&sound).cloned() else {
            self.missing_clips += 1;
            return Ok(false);
        };

        let position = request.position;
        let base = request
            .volume_override
            .or_else(|| self.audio_event_volume_override(&event.name))
            .unwrap_or_else(|| event.base_volume(&mut self.random));
        let mut volume = base * self.attenuation(request, position);
        volume *= self.group_volume_for(event, request);
        if position.is_some() {
            volume *= self.zoom_volume;
        }
        let settings = MixSettings {
            volume: volume.clamp(0.0, 1.0),
            pan: self.pan(position),
            pitch: event.pitch(&mut self.random),
            category: event.sound_type,
        };
        let mixer = self.mixer.play(&clip, settings)?;
        // `loop_count == 0` with the LOOP control is the upstream "permanent sound" case: it
        // restarts forever. A non-looping event stores `Some(0)` and never restarts.
        let loops_left = if portion == Portion::Sound
            && event.controls.contains(AudioControls::LOOP)
        {
            if event.loop_count == 0 {
                None
            } else {
                Some(event.loop_count - 1)
            }
        } else {
            Some(0)
        };
        self.playing.insert(
            handle,
            PlayingAudio {
                event: Arc::clone(event),
                which: portion.which(),
                position,
                owner: request.owner,
                mixer,
                pitch: settings.pitch,
                volume: settings.volume,
                category: event.sound_type,
                loops_left,
                portion,
                explicit,
                all_next: next_all,
                chain_request: request.clone(),
            },
        );
        Ok(true)
    }

    /// Uniform random index for attack/decay picks (upstream `generatePlayInfo`).
    fn pick_uniform(&mut self, length: usize) -> Option<usize> {
        if length == 0 {
            return None;
        }
        #[allow(clippy::cast_precision_loss)]
        let scaled = self.random.next_f32() * length as f32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some((scaled as usize).min(length - 1))
    }

    /// Next sound index for the main list (`AudioEventRTS::generateFilename`): random with
    /// no immediate repeat under `AC_RANDOM`, round-robin otherwise.
    fn next_selection_index(
        &mut self,
        event: &AudioEvent,
        time_of_day: crate::event::TimeOfDay,
        length: usize,
    ) -> Option<usize> {
        if length == 0 {
            return None;
        }
        let key = format!("{}|{:?}|{:?}", event.name, PlayingWhich::Sound, time_of_day);
        let state = self.selection.entry(key).or_default();
        if event.controls.contains(AudioControls::RANDOM) {
            #[allow(clippy::cast_precision_loss)]
            let scaled = self.random.next_f32() * length as f32;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let mut index = (scaled as usize).min(length - 1);
            if state.last_random == Some(index) && length > 2 {
                index = (index + 1) % length;
            }
            state.last_random = Some(index);
            Some(index)
        } else {
            let index = state.round_robin % length;
            state.round_robin = index + 1;
            Some(index)
        }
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
