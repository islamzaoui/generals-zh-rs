//! Typed INI definition tables owned by the audio layer (`AudioEvent`, `AudioSettings`,
//! `MusicTrack`, `DialogEvent`, `MiscAudio`, `EvaEvent`).

pub mod audio_event;
pub mod audio_settings;
pub mod misc_audio;
#[cfg(test)]
mod tests;

pub use audio_event::AudioEventInfo;
pub use audio_settings::{AudioSettings, SpeakerType};
pub use misc_audio::MiscAudio;
