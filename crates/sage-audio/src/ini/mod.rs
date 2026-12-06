//! Typed INI definition tables owned by the audio layer (`AudioEvent`, `AudioSettings`,
//! `MusicTrack`, `DialogEvent`, `MiscAudio`, `EvaEvent`).

pub mod audio_event;
#[cfg(test)]
mod tests;

pub use audio_event::AudioEventInfo;
