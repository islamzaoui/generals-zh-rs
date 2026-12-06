//! `AudioSettings` block: output format, folders, provider preferences, and volume defaults.
//!
//! Ported from: `Core/GameEngine/Source/Common/Audio/GameAudio.cpp`
//! (`audioSettingsFieldParseTable`, `parseSpeakerType`, `INI::parseAudioSettingsDefinition`),
//! `Core/GameEngine/Include/Common/AudioSettings.h` (`AudioSettings` defaults) and
//! `AudioManager::translateSpeakerTypeToUnsignedInt`.
//!
//! Deliberate differences:
//!
//! * `Default2DSpeakerType` / `Default3DSpeakerType` use [`SpeakerType`]. An unknown speaker name
//!   is a typed error; upstream silently maps it to `2 Speakers`.
//! * The `Preferred*` volumes and providers that upstream copies from `OptionPreferences` are not
//!   read here. They belong to the launch layer, which applies them after parsing.
//! * `Relative2DVolume` keeps its unclamped value. Upstream clamps into a local variable that it
//!   never stores, so the stored value is also unclamped.

use sage_ini::value::IniEnum;

/// Speaker configuration names (`TheSpeakerTypes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpeakerType {
    /// `2 Speakers` (upstream index 0, the fallback).
    #[default]
    TwoSpeakers,
    /// `Headphones`.
    Headphones,
    /// `Surround Sound`.
    SurroundSound,
    /// `4 Speaker`.
    FourSpeakers,
    /// `5.1 Surround`.
    FiveOneSurround,
    /// `7.1 Surround`.
    SevenOneSurround,
}

impl IniEnum for SpeakerType {
    const KIND: &'static str = "speaker type";

    const NAMES: &'static [(&'static str, Self)] = &[
        ("2 Speakers", Self::TwoSpeakers),
        ("Headphones", Self::Headphones),
        ("Surround Sound", Self::SurroundSound),
        ("4 Speaker", Self::FourSpeakers),
        ("5.1 Surround", Self::FiveOneSurround),
        ("7.1 Surround", Self::SevenOneSurround),
    ];
}

sage_ini::ini_block! {
    /// The `AudioSettings` block (one per install).
    pub struct AudioSettings : "AudioSettings" {
        /// Root folder of the audio tree (`AudioRoot`).
        "AudioRoot" => audio_root: String, text = String::new();
        /// Folder of sound effects (`SoundsFolder`).
        "SoundsFolder" => sounds_folder: String, text = String::new();
        /// Folder of music tracks (`MusicFolder`).
        "MusicFolder" => music_folder: String, text = String::new();
        /// Folder of streamed audio (`StreamingFolder`).
        "StreamingFolder" => streaming_folder: String, text = String::new();
        /// File extension of sound effects (`SoundsExtension`).
        "SoundsExtension" => sounds_extension: String, text = String::new();
        /// Whether digital output is used (`UseDigital`).
        "UseDigital" => use_digital: bool, boolean = false;
        /// Whether MIDI output is used (`UseMidi`).
        "UseMidi" => use_midi: bool, boolean = false;
        /// Output sample rate in Hz (`OutputRate`).
        "OutputRate" => output_rate: i32, integer = 0;
        /// Output bit depth (`OutputBits`).
        "OutputBits" => output_bits: i32, integer = 0;
        /// Output channel count (`OutputChannels`).
        "OutputChannels" => output_channels: i32, integer = 0;
        /// Number of 2D sample voices (`SampleCount2D`).
        "SampleCount2D" => sample_count_2d: i32, integer = 0;
        /// Number of 3D sample voices (`SampleCount3D`).
        "SampleCount3D" => sample_count_3d: i32, integer = 0;
        /// Number of streaming voices (`StreamCount`).
        "StreamCount" => stream_count: i32, integer = 0;
        /// First preferred 3D provider (`Preferred3DHW1`).
        "Preferred3DHW1" => preferred_3d_hw1: String, text = String::new();
        /// Second preferred 3D provider (`Preferred3DHW2`).
        "Preferred3DHW2" => preferred_3d_hw2: String, text = String::new();
        /// Third preferred 3D provider (`Preferred3DHW3`).
        "Preferred3DHW3" => preferred_3d_hw3: String, text = String::new();
        /// Fourth preferred 3D provider (`Preferred3DHW4`).
        "Preferred3DHW4" => preferred_3d_hw4: String, text = String::new();
        /// Software 3D provider (`Preferred3DSW`).
        "Preferred3DSW" => preferred_3d_sw: String, text = String::new();
        /// Default 2D speaker configuration (`Default2DSpeakerType`).
        "Default2DSpeakerType" => default_speaker_type_2d: SpeakerType, phrase_symbol = SpeakerType::TwoSpeakers;
        /// Default 3D speaker configuration (`Default3DSpeakerType`).
        "Default3DSpeakerType" => default_speaker_type_3d: SpeakerType, phrase_symbol = SpeakerType::TwoSpeakers;
        /// Volume below which a sample is culled (`MinSampleVolume`, a percentage).
        "MinSampleVolume" => min_sample_volume: f32, percent = 0.0;
        /// Whether 3D sounds fade over their range (`Use3DSoundRangeVolumeFade`).
        "Use3DSoundRangeVolumeFade" => use_3d_range_fade: bool, boolean = true;
        /// Exponent of the 3D range fade (`3DSoundRangeVolumeFadeExponent`).
        "3DSoundRangeVolumeFadeExponent" => range_fade_exponent: f32, decimal = 4.0;
        /// Global minimum audible range (`GlobalMinRange`).
        "GlobalMinRange" => global_min_range: i32, integer = 0;
        /// Global maximum audible range (`GlobalMaxRange`).
        "GlobalMaxRange" => global_max_range: i32, integer = 0;
        /// Logic frames between ambient drawable sounds (`TimeBetweenDrawableSounds`).
        "TimeBetweenDrawableSounds" => drawable_ambient_frames: u32, duration = 0;
        /// Logic frames over which audio fades out (`TimeToFadeAudio`).
        "TimeToFadeAudio" => fade_audio_frames: u32, duration = 0;
        /// Maximum audio cache size in bytes (`AudioFootprintInBytes`).
        "AudioFootprintInBytes" => max_cache_size: u32, unsigned = 0;
        /// 2D volume relative to 3D (`Relative2DVolume`, a percentage in -100..100).
        "Relative2DVolume" => relative_2d_volume: f32, percent = 0.0;
        /// Default sound-effect volume (`DefaultSoundVolume`).
        "DefaultSoundVolume" => default_sound_volume: f32, percent = 1.0;
        /// Default 3D sound-effect volume (`Default3DSoundVolume`).
        "Default3DSoundVolume" => default_3d_sound_volume: f32, percent = 1.0;
        /// Default speech volume (`DefaultSpeechVolume`).
        "DefaultSpeechVolume" => default_speech_volume: f32, percent = 1.0;
        /// Default music volume (`DefaultMusicVolume`).
        "DefaultMusicVolume" => default_music_volume: f32, percent = 1.0;
        /// Default money transaction volume (`DefaultMoneyTransactionVolume`). Zero Hour defaults
        /// to silent because the money sounds did not work originally.
        "DefaultMoneyTransactionVolume" => default_money_transaction_volume: f32, percent = 0.0;
        /// Microphone height above the terrain (`MicrophoneDesiredHeightAboveTerrain`).
        "MicrophoneDesiredHeightAboveTerrain" => microphone_height: f32, decimal = 0.0;
        /// Largest share of the ground-to-camera distance the microphone may use
        /// (`MicrophoneMaxPercentageBetweenGroundAndCamera`).
        "MicrophoneMaxPercentageBetweenGroundAndCamera" => microphone_max_percentage: f32, percent = 0.0;
        /// Closest zoom distance for the microphone (`ZoomMinDistance`).
        "ZoomMinDistance" => zoom_min_distance: f32, decimal = 0.0;
        /// Farthest zoom distance for the microphone (`ZoomMaxDistance`).
        "ZoomMaxDistance" => zoom_max_distance: f32, decimal = 0.0;
        /// Sound volume change per zoom step (`ZoomSoundVolumePercentageAmount`).
        "ZoomSoundVolumePercentageAmount" => zoom_sound_volume_amount: f32, percent = 0.0;
    }
}
