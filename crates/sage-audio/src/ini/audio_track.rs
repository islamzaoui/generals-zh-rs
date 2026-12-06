//! `MusicTrack` and `DialogEvent` blocks.
//!
//! Ported from: `Core/GameEngine/Source/Common/INI/INIAudioEventInfo.cpp`
//! (`INI::parseMusicTrackDefinition`, `INI::parseDialogDefinition`).
//!
//! Upstream reads both blocks through `AudioEventInfo::getFieldParse()`, so they use the same
//! typed table as `AudioEvent` (see [`AudioEventInfo`]). The `MusicTrack` and `DialogEvent`
//! wrappers differ only in the block token they read and in the default record they copy.
//! [`parse_audio_tracks`] runs the upstream order: each block starts from a copy of the record
//! named `DefaultMusicTrack` or `DefaultDialog` if one was already parsed, then its own fields
//! override that copy, then its sound type is assigned.

use std::collections::BTreeMap;

use super::AudioEventInfo;
use sage_ini::block::{IniBlockDef, parse_block_from};
use sage_ini::{IniBlock, IniDocument, NamedBlock, ParseError, parse_document_as};

/// Record copied into every `MusicTrack` block parsed after it (`TheAudio->findAudioEventInfo`).
pub const DEFAULT_MUSIC_TRACK: &str = "DefaultMusicTrack";
/// Record copied into every `DialogEvent` block parsed after it.
pub const DEFAULT_DIALOG: &str = "DefaultDialog";

/// Sound type assigned to a record by its block kind (`AudioEventInfo::m_soundType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioType {
    /// `AT_SoundEffect`, the `AudioEvent` block kind.
    SoundEffect,
    /// `AT_Music`, the `MusicTrack` block kind.
    Music,
    /// `AT_Streaming`, the `DialogEvent` block kind.
    Streaming,
}

/// One music or dialog record after the default copy and sound-type assignment.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioTrackDefinition {
    /// Name written on the block header.
    pub name: Option<String>,
    /// Sound type assigned by the block kind.
    pub audio_type: AudioType,
    /// Parsed record, including every field copied from the default.
    pub event: AudioEventInfo,
}

/// Parses `MusicTrack` and `DialogEvent` blocks in source order with the upstream default copy.
///
/// A block copies the default record only when that record was parsed earlier in the same
/// document, as `INI::parseMusicTrackDefinition` does. A later block with the same name replaces
/// the earlier record, matching upstream's reuse of the existing `AudioEventInfo` slot.
///
/// # Errors
///
/// Returns the first [`ParseError`] encountered.
pub fn parse_audio_tracks(document: &IniDocument) -> Result<Vec<AudioTrackDefinition>, ParseError> {
    let mut registry: BTreeMap<String, AudioEventInfo> = BTreeMap::new();
    let mut tracks = Vec::new();
    for block in &document.blocks {
        let (audio_type, default_name) = match block.kind.as_str() {
            "MusicTrack" => (AudioType::Music, DEFAULT_MUSIC_TRACK),
            "DialogEvent" => (AudioType::Streaming, DEFAULT_DIALOG),
            _ => continue,
        };
        let base = registry.get(default_name).cloned().unwrap_or_default();
        let event = parse_track_block(block, base)?;
        if let Some(name) = &block.name {
            registry.insert(name.clone(), event.clone());
        }
        tracks.push(AudioTrackDefinition {
            name: block.name.clone(),
            audio_type,
            event,
        });
    }
    Ok(tracks)
}

/// Parses every `MusicTrack` block in source order.
///
/// # Errors
///
/// Returns the first [`ParseError`] encountered.
pub fn parse_music_tracks(
    document: &IniDocument,
) -> Result<Vec<NamedBlock<AudioEventInfo>>, ParseError> {
    parse_document_as::<AudioEventInfo>(document, "MusicTrack")
}

/// Parses every `DialogEvent` block in source order.
///
/// # Errors
///
/// Returns the first [`ParseError`] encountered.
pub fn parse_dialog_events(
    document: &IniDocument,
) -> Result<Vec<NamedBlock<AudioEventInfo>>, ParseError> {
    parse_document_as::<AudioEventInfo>(document, "DialogEvent")
}

/// Parses one track block over `base`, reading it with the `AudioEvent` table.
fn parse_track_block(block: &IniBlock, base: AudioEventInfo) -> Result<AudioEventInfo, ParseError> {
    let retokened = IniBlock {
        kind: AudioEventInfo::BLOCK.to_owned(),
        ..block.clone()
    };
    parse_block_from(&retokened, base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sage_ini::parse_ini;

    #[test]
    fn music_track_and_dialog_blocks_use_the_audio_event_table() {
        let source = "MusicTrack Theme\nFilename = theme.mp3\nEnd\nDialogEvent Line\nFilename = line.wav\nEnd\n";
        let document = parse_ini(source, "SoundEffects.ini").unwrap();

        let tracks = parse_music_tracks(&document).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].name.as_deref(), Some("Theme"));
        assert_eq!(tracks[0].value.filename, "theme.mp3");

        let dialogs = parse_dialog_events(&document).unwrap();
        assert_eq!(dialogs.len(), 1);
        assert_eq!(dialogs[0].name.as_deref(), Some("Line"));
        assert_eq!(dialogs[0].value.filename, "line.wav");
    }

    #[test]
    fn default_records_are_copied_before_each_blocks_own_fields() {
        let source = "MusicTrack DefaultMusicTrack\nVolume = 50%\nEnd\n\
MusicTrack Theme\nFilename = theme.mp3\nEnd\n\
DialogEvent DefaultDialog\nVolume = 25%\nEnd\n\
DialogEvent Line\nFilename = line.wav\nEnd\n";
        let document = parse_ini(source, "SoundEffects.ini").unwrap();

        let tracks = parse_audio_tracks(&document).unwrap();
        assert_eq!(tracks.len(), 4);
        assert_eq!(tracks[0].audio_type, AudioType::Music);
        assert_eq!(tracks[1].event.filename, "theme.mp3");
        assert_eq!(tracks[1].event.volume, 0.5);
        assert_eq!(tracks[1].audio_type, AudioType::Music);
        assert_eq!(tracks[3].audio_type, AudioType::Streaming);
        assert_eq!(tracks[3].event.filename, "line.wav");
        assert_eq!(tracks[3].event.volume, 0.25);
    }

    #[test]
    fn default_record_declared_after_a_block_is_not_copied() {
        let source = "MusicTrack Early\nFilename = early.mp3\nEnd\n\
MusicTrack DefaultMusicTrack\nVolume = 50%\nEnd\n";
        let document = parse_ini(source, "SoundEffects.ini").unwrap();

        let tracks = parse_audio_tracks(&document).unwrap();
        assert_eq!(tracks[0].event.volume, 1.0);
    }
}
