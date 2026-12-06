//! Video runtime wiring and the media startup the launcher uses.
//!
//! Ported from: `Core/GameEngineDevice/Source/VideoDevice/Bink/BinkVideoPlayer.cpp`
//! (`VideoPlayer::init`, `addVideo`, `open`, `update`, `loseFocus`, `regainFocus`, `setVolume`)
//! and `Core/GameEngine/Source/Common/INI/INIVideo.cpp` for the `Video.ini` registry the shell
//! menu reads.
//!
//! `Data/INI/Video.ini` (or the `Default` copy) fills the registry, the first readable movie is
//! probed and opened so the intro path is exercised, and the player is handed to the application
//! loop, which advances it with the frame clock and pauses it on focus loss. Movies resolve
//! through the player's upstream candidate paths (`Data/<language>/Movies/<stem>.bik` first),
//! and Bink movies decode through `sage-video`'s pure-Rust decoder.
//!
//! Audio startup lives in [`crate::media_audio`]; [`start_media`] starts both from one call site so
//! the process entry point runs the real subsystems.

use game_logic::launch::{CommandLine, OptionPreferences};
use sage_ini::parse_document;
use sage_vfs::VirtualFileSystem;
use sage_video::ini::Video as VideoRecord;
use sage_video::{ClipKind, VideoEntry, VideoPlayer, VideoSource};
use tracing::{info, warn};

use crate::media_audio::LauncherAudio;

/// Candidate locations of the video table, most specific first.
pub const VIDEO_INI_CANDIDATES: [&str; 2] = ["Data/INI/Video.ini", "Data/INI/Default/Video.ini"];

/// Finds the first candidate INI that exists in the mounted assets.
pub(crate) fn first_existing(
    vfs: &VirtualFileSystem,
    candidates: &[&str],
) -> Option<(String, String)> {
    for candidate in candidates {
        if let Ok(Some(bytes)) = vfs.read(candidate) {
            if let Ok(text) = String::from_utf8(bytes) {
                return Some(((*candidate).to_owned(), text));
            }
        }
    }
    None
}

/// Loads the `Video` table into the player's registry.
#[must_use]
pub fn load_videos(vfs: &VirtualFileSystem) -> Vec<VideoEntry> {
    let Some((path, text)) = first_existing(vfs, &VIDEO_INI_CANDIDATES) else {
        info!("No Video.ini was found in the mounted assets");
        return Vec::new();
    };
    let document = match sage_ini::parse_ini(&text, &path) {
        Ok(document) => document,
        Err(failure) => {
            warn!(%failure, %path, "Could not tokenize the video table");
            return Vec::new();
        }
    };
    match parse_document::<VideoRecord>(&document) {
        Ok(records) => records
            .into_iter()
            .filter_map(|record| {
                let internal_name = record.name.clone()?;
                Some(VideoEntry::new(
                    internal_name,
                    record.value.filename.clone(),
                    record.value.comment.clone(),
                ))
            })
            .collect(),
        Err(failure) => {
            warn!(%failure, %path, "Could not parse the video table");
            Vec::new()
        }
    }
}

/// What the launcher learned about a movie before opening it.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoProbe {
    /// Internal name of the movie.
    pub name: String,
    /// Frame width.
    pub width: u32,
    /// Frame height.
    pub height: u32,
    /// Frames in the movie.
    pub frames: u32,
    /// Frames per second.
    pub frames_per_second: f32,
    /// Whether this build can decode the frames.
    pub decodable: bool,
}

impl VideoProbe {
    /// Builds a probe from a container and its name.
    #[must_use]
    pub fn from_clip(name: &str, clip: &ClipKind) -> Self {
        Self {
            name: name.to_owned(),
            width: clip.width(),
            height: clip.height(),
            frames: clip.frame_count(),
            frames_per_second: clip.frames_per_second(),
            decodable: clip.decodable(),
        }
    }
}

/// Probes the registered movies in order and returns the first one that can be read.
#[must_use]
pub fn probe_first_video(player: &VideoPlayer, source: &dyn VideoSource) -> Option<VideoProbe> {
    for index in 0..player.num_videos() {
        let Some(entry) = player.video_at(index) else {
            continue;
        };
        match player.can_open(source, &entry.internal_name) {
            Ok(clip) => return Some(VideoProbe::from_clip(&entry.internal_name, &clip)),
            Err(sage_video::VideoError::MissingFile(path)) => {
                info!(%path, "Movie is not present in the mounted assets");
            }
            Err(failure) => {
                warn!(%failure, movie = %entry.internal_name, "Could not probe the movie");
            }
        }
    }
    None
}

/// Opens the first readable movie in the player, reporting the probe that was used.
///
/// # Errors
///
/// Propagates the [`VideoPlayer::open`] error for the selected movie.
pub fn open_first_video(
    player: &mut VideoPlayer,
    source: &dyn VideoSource,
) -> Option<(VideoProbe, Result<(), sage_video::VideoError>)> {
    let probe = probe_first_video(player, source)?;
    let outcome = player.open(source, &probe.name).map(|_| ());
    Some((probe, outcome))
}

/// Starts the launcher's audio and video subsystems from the mounted assets and launch options.
///
/// This is the call site the process entry point uses, so the event registry, the clip mounts, the
/// startup cue, the `Video.ini` registry, and the first-movie probe all run in the real launch
/// path; the shell menu reuses the same [`VideoPlayer`] once the menu port lands (Phase 3.2).
#[must_use]
pub fn start_media(
    command_line: &CommandLine,
    preferences: Option<&OptionPreferences>,
    vfs: &VirtualFileSystem,
) -> (LauncherAudio, VideoPlayer) {
    let mut audio =
        LauncherAudio::start_with_preferences(command_line.audio_enabled(), vfs, preferences);
    let (event_count, clip_count) = audio.registries();
    info!(
        events = event_count,
        clips = clip_count,
        mounted_clips = audio.mounted_clips(),
        device_backed = audio.is_device_backed(),
        "Audio manager ready"
    );
    if let Some(cue) = audio.play_startup_cue() {
        info!(event = %cue, "Played the audio startup cue");
    }

    let mut video = VideoPlayer::new();
    video.set_language(crate::localization::DEFAULT_LANGUAGE);
    for entry in load_videos(vfs) {
        video.add_video(entry);
    }
    if let Some(volume) = preferences.and_then(OptionPreferences::voice_volume) {
        video.set_volume(volume);
    }
    let enabled = command_line.video_enabled() && !command_line.no_cinematic;
    info!(
        movies = video.num_videos(),
        volume = video.volume(),
        video_enabled = enabled,
        "Video registry initialized"
    );
    if enabled {
        if let Some((probe, outcome)) = open_first_video(&mut video, vfs) {
            info!(
                movie = %probe.name,
                width = probe.width,
                height = probe.height,
                frames = probe.frames,
                fps = probe.frames_per_second,
                decodable = probe.decodable,
                "First movie opened"
            );
            if let Err(failure) = outcome {
                warn!(%failure, movie = %probe.name, "Movie cannot be decoded by this build");
            }
        }
    } else {
        info!("Video playback disabled by the command line");
    }
    (audio, video)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    static NEXT: AtomicU32 = AtomicU32::new(0);

    /// A temporary asset tree that is removed when the test ends.
    struct TempAssets(PathBuf);

    impl Drop for TempAssets {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn assets(files: &[(&str, &[u8])]) -> (TempAssets, VirtualFileSystem) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/launcher-media-tests")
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

    const SOUND_EFFECTS: &str = "AudioEvent TestCue\n  Sounds = test.wav\n  Volume = 80%\n  Control = LOOP\n  LoopCount = 0\n  Type = UI\nEnd\n";

    const VIDEOS: &str = "Video IntroMovie\n  Filename = intro.bik\n  Comment = Intro\nEnd\n";

    #[test]
    fn sound_effect_table_registers_events_and_mounts_clips() {
        let (_assets, vfs) = assets(&[
            ("Data/INI/SoundEffects.ini", SOUND_EFFECTS.as_bytes()),
            ("Data/Audio/test.wav", b"RIFFnot-really-a-wave"),
        ]);
        let (path, text) = first_existing(&vfs, &crate::media_audio::AUDIO_INI_CANDIDATES)
            .expect("mounted sound-effect table");
        let document = sage_ini::parse_ini(&text, &path).expect("tokenize sound effects");
        let records = parse_document::<sage_audio::ini::AudioEventInfo>(&document)
            .expect("parse sound effects");
        assert_eq!(records.len(), 1);
        assert!((records[0].value.volume - 0.8).abs() < 1e-6);

        let mut audio = LauncherAudio::start_with_preferences(false, &vfs, None);
        assert!(!audio.is_device_backed());
        assert_eq!(audio.registries(), (1, 1));
        assert_eq!(audio.mounted_clips(), 1);
        assert_eq!(audio.play_startup_cue().as_deref(), Some("TestCue"));
    }

    #[test]
    fn video_table_fills_the_registry() {
        let (_assets, vfs) = assets(&[("Data/INI/Video.ini", VIDEOS.as_bytes())]);
        let entries = load_videos(&vfs);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].internal_name, "IntroMovie");
        assert_eq!(entries[0].filename, "intro.bik");

        let mut player = VideoPlayer::new();
        for entry in entries {
            player.add_video(entry);
        }
        assert_eq!(player.num_videos(), 1);
        // The movie file is not mounted, so probing reports nothing readable.
        assert!(probe_first_video(&player, &vfs).is_none());
    }

    /// A minimal valid Bink header (16x16, 3 frames, 10 fps, no audio) in the on-disk layout.
    fn bik_header_bytes() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"BIKi");
        for field in [1024u32, 3, 512, 3, 16, 16, 10, 1, 0, 0] {
            bytes.extend_from_slice(&field.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn localized_movie_probes_through_the_language_path() {
        let (_assets, vfs) = assets(&[
            ("Data/INI/Video.ini", VIDEOS.as_bytes()),
            ("Data/English/Movies/intro.bik", &bik_header_bytes()),
        ]);
        let mut player = VideoPlayer::new();
        player.set_language(crate::localization::DEFAULT_LANGUAGE);
        for entry in load_videos(&vfs) {
            player.add_video(entry);
        }
        let probe = probe_first_video(&player, &vfs).expect("localized movie probes");
        assert_eq!(probe.name, "IntroMovie");
        assert_eq!((probe.width, probe.height, probe.frames), (16, 16, 3));
        assert!(probe.decodable, "Bink movies decode through sage-video now");
    }

    #[test]
    fn video_volume_follows_the_preference_and_clamps() {
        let mut player = VideoPlayer::new();
        player.set_volume(0.25);
        assert!((player.volume() - 0.25).abs() < f32::EPSILON);
        player.set_volume(4.0);
        assert!((player.volume() - 1.0).abs() < f32::EPSILON);
    }
}
