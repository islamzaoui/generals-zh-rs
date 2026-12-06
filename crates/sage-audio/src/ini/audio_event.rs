//! `AudioEvent` blocks from `AudioSettings`/`SoundEffects` INI files.
//!
//! Ported from: `Core/GameEngine/Source/Common/INI/INIAudioEventInfo.cpp`
//! (`AudioEventInfo` field table: `Filename`, `Volume`, `VolumeShift`, `MinVolume`, `PitchShift`,
//! `Delay`, `Limit`, `LoopCount`, `Priority`, `Type`, `Control`, `Sounds*`, `MinRange`,
//! `MaxRange`, `LowPassCutoff`).

sage_ini::ini_block! {
    /// One sound definition.
    pub struct AudioEventInfo : "AudioEvent" {
        /// Single sound file, when the event is not a sound list.
        "Filename" => filename: String, text = String::new();
        /// Base volume as a percentage.
        "Volume" => volume: f32, percent(0.0, 4.0) = 1.0;
        /// Random volume jitter as a percentage.
        "VolumeShift" => volume_shift: f32, percent(0.0, 1.0) = 0.0;
        /// Lower bound applied to the mixed volume.
        "MinVolume" => min_volume: f32, percent(0.0, 4.0) = 0.0;
        /// `parsePitchShift`: lowest and highest pitch multiplier.
        "PitchShift" => pitch_shift: [f32; 2], pair = [1.0, 1.0];
        /// `parseDelay`: earliest and latest start delay in seconds.
        "Delay" => delay: [f32; 2], pair = [0.0, 0.0];
        /// Maximum number of simultaneous instances.
        "Limit" => limit: i32, integer(0, 1000) = 0;
        /// Number of times the sound repeats.
        "LoopCount" => loop_count: i32, integer(0, 100_000) = 0;
        /// Priority bucket, an `AudioPriority` index.
        "Priority" => priority: String, text = String::new();
        /// Sound types as a bit string (`theSoundTypeNames`).
        "Type" => sound_type: Vec<String>, names = Vec::new();
        /// Playback controls as a bit string (`theAudioControlNames`).
        "Control" => control: Vec<String>, names = Vec::new();
        /// Default sound list.
        "Sounds" => sounds: Vec<String>, names = Vec::new();
        /// Night-time sound list.
        "SoundsNight" => sounds_night: Vec<String>, names = Vec::new();
        /// Evening sound list.
        "SoundsEvening" => sounds_evening: Vec<String>, names = Vec::new();
        /// Morning sound list.
        "SoundsMorning" => sounds_morning: Vec<String>, names = Vec::new();
        /// Attack sound list.
        "Attack" => attack: Vec<String>, names = Vec::new();
        /// Decay sound list.
        "Decay" => decay: Vec<String>, names = Vec::new();
        /// Distance at which the event starts attenuating.
        "MinRange" => min_range: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Distance at which the event can no longer be heard.
        "MaxRange" => max_range: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Low-pass filter cutoff as a fraction of the sample rate.
        "LowPassCutoff" => low_pass_cutoff: f32, percent(0.0, 1.0) = 1.0;
    }
}
