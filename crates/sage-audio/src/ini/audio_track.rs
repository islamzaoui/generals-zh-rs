//! `MusicTrack` and `DialogEvent` blocks.
//!
//! Ported from: `Core/GameEngine/Source/Common/INI/INIAudioEventInfo.cpp`
//! (`INI::parseMusicTrackDefinition`, `INI::parseDialogDefinition`).
//!
//! Upstream reads both blocks through `AudioEventInfo::getFieldParse()`, so they use the same
//! typed table as `AudioEvent` (see [`AudioEventInfo`]). The `MusicTrack` and `DialogEvent`
//! wrappers differ only in the block token they read. Upstream also copies the
//! `DefaultMusicTrack` / `DefaultDialog` event into the new record before parsing, and sets the
//! sound type to `AT_Music` / `AT_Streaming`. Those steps are not part of this table; they belong
//! to the audio manager that registers the parsed events.

use super::AudioEventInfo;
use sage_ini::{IniDocument, NamedBlock, ParseError, parse_document_as};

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

#[cfg(test)]
mod tests {
    use super::*;
    use sage_ini::parse_ini;

    #[test]
    fn music_track_and_dialog_blocks_use_the_audio_event_table() {
        let source = "MusicTrack Theme\n\
Filename = theme.mp3\n\
End\n\
DialogEvent Line\n\
Filename = line.wav\n\
End\n";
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
}
