//! Retail audio table loading: `AudioManager::init` directory order and file resolution.
//!
//! Ported from: `Core/GameEngine/Source/Common/Audio/GameAudio.cpp` (`AudioManager::init`,
//! `parseAudioSettingsDefinition`) and
//! `Core/GameEngine/Source/Common/Audio/AudioEventRTS.cpp`
//! (`generateFilenamePrefix`, `generateFilenameExtension`, `adjustForLocalization`).

use sage_audio::ini::{
    AudioEventInfo, AudioSettings, AudioTrackDefinition, MiscAudio, parse_audio_tracks,
};
use sage_audio::{AudioEvent, AudioType};
use sage_ini::block::parse_block_from;
use sage_ini::{IniBlockDef, IniDocument, parse_document};
use sage_vfs::VirtualFileSystem;
use tracing::warn;

use super::{AUDIO_INI_DIRECTORIES, runtime_audio_event};

/// Everything the retail audio table loads, before it reaches the manager.
pub(super) struct RetailAudio {
    pub(super) events: Vec<AudioEvent>,
    pub(super) settings: Option<AudioSettings>,
    pub(super) misc_audio: Option<MiscAudio>,
    pub(super) music_tracks: Vec<String>,
}

/// Folder/extension layout from `AudioSettings` (`generateFilenamePrefix` /
/// `generateFilenameExtension`), with retail-shaped fallbacks when a value is absent.
pub(super) struct AudioLayout {
    root: String,
    sounds_folder: String,
    music_folder: String,
    streaming_folder: String,
    extension: String,
    language: Option<String>,
}

impl AudioLayout {
    fn from_settings(settings: Option<&AudioSettings>, language: Option<String>) -> Self {
        fn field(value: Option<&str>, fallback: &str) -> String {
            let value = value.unwrap_or_default().replace('\\', "/");
            let value = value.trim_matches('/');
            if value.is_empty() {
                fallback.to_owned()
            } else {
                value.to_owned()
            }
        }
        let get = |pick: fn(&AudioSettings) -> &String| settings.map(pick).map(String::as_str);
        Self {
            root: field(get(|s| &s.audio_root), "Data/Audio"),
            sounds_folder: field(get(|s| &s.sounds_folder), "SoundEffects"),
            music_folder: field(get(|s| &s.music_folder), "Music"),
            streaming_folder: field(get(|s| &s.streaming_folder), "Streaming"),
            extension: field(get(|s| &s.sounds_extension), "wav"),
            language,
        }
    }

    fn folder(&self, sound_type: AudioType) -> &str {
        match sound_type {
            AudioType::Music => &self.music_folder,
            AudioType::Streaming => &self.streaming_folder,
            AudioType::SoundEffect => &self.sounds_folder,
        }
    }

    /// Canonical virtual path for one INI sound name: `AudioRoot\<folder>\<name>` with the
    /// sounds extension appended for non-music types when the name carries none, preferring
    /// the localized subfolder when the file exists there (`adjustForLocalization`).
    fn canonical(&self, vfs: &VirtualFileSystem, sound_type: AudioType, name: &str) -> String {
        if name.contains('/') || name.contains('\\') {
            return name.replace('\\', "/");
        }
        let file = if sound_type != AudioType::Music && !has_extension(name) {
            format!("{name}.{}", self.extension)
        } else {
            name.to_owned()
        };
        let folder = self.folder(sound_type);
        if let Some(language) = &self.language {
            let localized = format!("{}/{folder}/{language}/{file}", self.root);
            if vfs.exists(&localized) {
                return localized;
            }
        }
        format!("{}/{folder}/{file}", self.root)
    }
}

fn has_extension(name: &str) -> bool {
    name.rsplit('/').next().unwrap_or(name).contains('.')
}

/// Loads the whole retail audio table in upstream `AudioManager::init` order. Later files
/// overwrite same-named events (`INI_LOAD_OVERWRITE`); `AudioEvent` blocks copy
/// `DefaultSoundEffect` when one was already parsed, music/dialog blocks go through
/// [`parse_audio_tracks`], and music tracks join the rotation (the `DefaultMusicTrack`
/// record itself excluded â€” upstream only adds a track once a default exists).
/// Event registry under construction: `(name, record, block-kind type)` in first-seen order.
type Registry = Vec<(String, AudioEventInfo, AudioType)>;

/// Inserts or replaces one record (`INI_LOAD_OVERWRITE` same-name semantics).
fn insert_event(registry: &mut Registry, name: String, info: AudioEventInfo, sound_type: AudioType) {
    if let Some(slot) = registry.iter_mut().find(|(existing, _, _)| *existing == name) {
        slot.1 = info;
        slot.2 = sound_type;
    } else {
        registry.push((name, info, sound_type));
    }
}

/// Collects one document's `AudioEvent` blocks, copying `DefaultSoundEffect` when parsed.
fn collect_audio_events(
    document: &IniDocument,
    registry: &mut Registry,
    default_sound_effect: &mut Option<AudioEventInfo>,
) {
    for block in &document.blocks {
        if block.kind != AudioEventInfo::BLOCK {
            continue;
        }
        let base = default_sound_effect.clone().unwrap_or_default();
        match parse_block_from(block, base) {
            Ok(info) => {
                let Some(name) = block.name.clone() else {
                    continue;
                };
                if name == "DefaultSoundEffect" {
                    *default_sound_effect = Some(info.clone());
                }
                insert_event(registry, name, info, AudioType::SoundEffect);
            }
            Err(failure) => warn!(%failure, "Could not parse an AudioEvent block"),
        }
    }
}

/// Collects one document's `MusicTrack`/`DialogEvent` blocks and music rotation entries.
fn collect_tracks(document: &IniDocument, registry: &mut Registry, music_tracks: &mut Vec<String>, path: &str) {
    match parse_audio_tracks(document) {
        Ok(definitions) => {
            for definition in definitions {
                let AudioTrackDefinition {
                    name,
                    audio_type,
                    event: info,
                } = definition;
                let Some(name) = name else {
                    continue;
                };
                let sound_type = match audio_type {
                    sage_audio::ini::AudioType::SoundEffect => AudioType::SoundEffect,
                    sage_audio::ini::AudioType::Music => AudioType::Music,
                    sage_audio::ini::AudioType::Streaming => AudioType::Streaming,
                };
                if sound_type == AudioType::Music
                    && name != sage_audio::ini::DEFAULT_MUSIC_TRACK
                    && !music_tracks.contains(&name)
                {
                    music_tracks.push(name.clone());
                }
                insert_event(registry, name, info, sound_type);
            }
        }
        Err(failure) => warn!(%failure, %path, "Could not parse music/dialog blocks"),
    }
}

pub(super) fn load_retail_audio(vfs: &VirtualFileSystem, language: Option<String>) -> RetailAudio {
    let mut registry: Registry = Vec::new();
    let mut settings: Option<AudioSettings> = None;
    let mut misc_audio: Option<MiscAudio> = None;
    let mut music_tracks: Vec<String> = Vec::new();
    let mut default_sound_effect: Option<AudioEventInfo> = None;

    for path in ordered_ini_paths(vfs) {
        let Ok(Some(bytes)) = vfs.read(&path) else {
            continue;
        };
        let Ok(text) = String::from_utf8(bytes) else {
            warn!(%path, "Audio INI is not valid UTF-8; skipped");
            continue;
        };
        let document = match sage_ini::parse_ini(&text, &path) {
            Ok(document) => document,
            Err(failure) => {
                warn!(%failure, %path, "Could not tokenize an audio INI");
                continue;
            }
        };

        if let Ok(records) = parse_document::<AudioSettings>(&document) {
            if let Some(record) = records.last() {
                settings = Some(record.value.clone());
            }
        }
        if let Ok(records) = parse_document::<MiscAudio>(&document) {
            if let Some(record) = records.last() {
                misc_audio = Some(record.value.clone());
            }
        }

        collect_audio_events(&document, &mut registry, &mut default_sound_effect);
        collect_tracks(&document, &mut registry, &mut music_tracks, &path);
    }

    let layout = AudioLayout::from_settings(settings.as_ref(), language);
    let events = registry
        .into_iter()
        .map(|(name, info, sound_type)| {
            let mut event = runtime_audio_event(&name, &info, sound_type);
            rewrite_event_paths(&mut event, &layout, vfs);
            event
        })
        .collect();

    RetailAudio {
        events,
        settings,
        misc_audio,
        music_tracks,
    }
}

/// Every audio INI in the mounted assets, in upstream directory order (paths are already
/// sorted by the VFS index). The legacy flat `SoundEffects.ini` candidates are included at
/// the sound-effects stage for installs that keep the table outside the directory layout.
fn ordered_ini_paths(vfs: &VirtualFileSystem) -> Vec<String> {
    let all: Vec<&str> = vfs.virtual_paths().collect();
    let mut ordered: Vec<String> = Vec::new();
    for directory in &AUDIO_INI_DIRECTORIES {
        let prefix = format!("{}/", directory.to_lowercase());
        for path in &all {
            let is_ini = std::path::Path::new(path)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ini"));
            if path.starts_with(&prefix) && is_ini {
                ordered.push((*path).to_owned());
            }
        }
        if directory.ends_with("SoundEffects") && !directory.contains("Default") {
            for candidate in ["data/ini/default/soundeffects.ini", "data/ini/soundeffects.ini"] {
                if all.contains(&candidate) && !ordered.iter().any(|path| path == candidate) {
                    ordered.push(candidate.to_owned());
                }
            }
        }
    }
    ordered
}

/// Rewrites an event's bare INI sound names to canonical asset paths.
fn rewrite_event_paths(event: &mut AudioEvent, layout: &AudioLayout, vfs: &VirtualFileSystem) {
    let sound_type = event.sound_type;
    for list in [
        &mut event.sounds,
        &mut event.sounds_morning,
        &mut event.sounds_evening,
        &mut event.sounds_night,
        &mut event.attack_sounds,
        &mut event.decay_sounds,
    ] {
        for entry in list.iter_mut() {
            if !entry.is_empty() {
                *entry = layout.canonical(vfs, sound_type, entry);
            }
        }
    }
    if !event.filename.is_empty() {
        event.filename = layout.canonical(vfs, sound_type, &event.filename.clone());
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::media_audio::LauncherAudio;

    static NEXT: AtomicU32 = AtomicU32::new(0);

    struct TempAssets(PathBuf);

    impl Drop for TempAssets {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn assets(files: &[(&str, &[u8])]) -> (TempAssets, VirtualFileSystem) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/launcher-audio-tests")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        for (relative, contents) in files {
            let path = root.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("asset directory");
            }
            fs::write(&path, contents).expect("asset file");
        }
        let mut vfs = VirtualFileSystem::default();
        vfs.mount_directory(&root).expect("mount assets");
        (TempAssets(root), vfs)
    }

    const SETTINGS: &str = "AudioSettings\nAudioRoot = Data/Audio\nSoundsFolder = SoundEffects\nMusicFolder = Music\nStreamingFolder = Streaming\nSoundsExtension = wav\nEnd\n";
    const EFFECTS: &str = "AudioEvent TankFire\nSounds = tank_fire\nVolume = 80%\nEnd\n";
    const MUSIC: &str =
        "MusicTrack MenuTheme\nFilename = menu.mp3\nEnd\nDialogEvent IntroLine\nFilename = intro_line\nEnd\n";

    #[test]
    fn retail_layout_resolves_extensionless_names_and_fills_the_music_rotation() {
        let (_assets, vfs) = assets(&[
            ("Data/INI/AudioSettings/AudioSettings.ini", SETTINGS.as_bytes()),
            ("Data/INI/SoundEffects/effects.ini", EFFECTS.as_bytes()),
            ("Data/INI/Music/music.ini", MUSIC.as_bytes()),
            ("Data/Audio/SoundEffects/tank_fire.wav", b"fire"),
            ("Data/Audio/Music/menu.mp3", b"theme"),
            ("Data/Audio/Streaming/intro_line.wav", b"line"),
        ]);

        let mut audio = LauncherAudio::start_with_preferences(false, &vfs, None);
        assert_eq!(audio.registries(), (3, 3), "TankFire + MenuTheme + IntroLine, all mounted");
        assert_eq!(audio.music_track_count(), 1, "the music track joins the rotation");
        assert_eq!(audio.audio_settings().map(|s| s.sounds_extension.as_str()), Some("wav"));

        let retail = load_retail_audio(&vfs, None);
        let tank = retail.events.iter().find(|e| e.name == "TankFire").expect("tank event");
        assert_eq!(tank.sounds, ["Data/Audio/SoundEffects/tank_fire.wav"]);
        assert_eq!(tank.sound_type, AudioType::SoundEffect);
        let theme = retail.events.iter().find(|e| e.name == "MenuTheme").expect("music event");
        assert_eq!(theme.sound_type, AudioType::Music);
        assert_eq!(theme.filename, "Data/Audio/Music/menu.mp3");
        let line = retail.events.iter().find(|e| e.name == "IntroLine").expect("dialog event");
        assert_eq!(line.sound_type, AudioType::Streaming);
        assert_eq!(line.filename, "Data/Audio/Streaming/intro_line.wav");

        assert!(audio.play_named("TankFire"), "extensionless INI name resolves to the wav clip");
    }

    #[test]
    fn movie_pcm_reaches_the_recording_mixer_and_mute_blocks_it() {
        let vfs = VirtualFileSystem::default();
        let mut audio = LauncherAudio::start_with_preferences(false, &vfs, None);
        assert!(!audio.is_device_backed(), "enabled=false uses the recording mixer");

        assert!(audio.play_movie_pcm(&[0i16; 800], 8000, 1), "unmuted chunk plays");
        audio.set_focused(false);
        assert!(!audio.play_movie_pcm(&[0i16; 800], 8000, 1), "focus-loss mute drops chunks");
        audio.set_focused(true);
        assert!(audio.play_movie_pcm(&[0i16; 800], 8000, 1), "refocus resumes playback");
        assert!(!audio.play_movie_pcm(&[], 8000, 1), "empty chunk is refused");
    }

    #[test]
    fn localized_files_win_when_they_exist() {
        let (_assets, vfs) = assets(&[
            ("Data/Audio/SoundEffects/beep.wav", b"generic"),
            ("Data/Audio/SoundEffects/English/beep.wav", b"localized"),
        ]);
        let layout = AudioLayout::from_settings(None, Some("English".to_owned()));
        assert_eq!(
            layout.canonical(&vfs, AudioType::SoundEffect, "beep"),
            "Data/Audio/SoundEffects/English/beep.wav"
        );
        let plain = AudioLayout::from_settings(None, None);
        assert_eq!(
            plain.canonical(&vfs, AudioType::SoundEffect, "beep"),
            "Data/Audio/SoundEffects/beep.wav"
        );
    }
}

