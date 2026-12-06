//! Video player and stream registry.
//!
//! Ported from: `Core/GameEngineDevice/Source/VideoDevice/Bink/BinkVideoPlayer.cpp`
//! (`VideoPlayer::init`/`update`/`open`/`load`/`closeAllStreams`/`loseFocus`/`regainFocus`) and
//! `Core/GameEngine/Include/GameClient/VideoPlayer.h` (the `Video` record and the stream list).
//!
//! `VideoPlayer` owns the registry of movies the shell can request (filled from the `Video` INI
//! table) and the list of open streams. Opening probes the file: a `SAGEVID` clip gets its own
//! decoder and a Bink movie decodes through the pure-Rust `infinitier_bik_decoder` crate (see
//! [`super::bink_stream`]); a movie outside the Bink 1 family reports
//! [`crate::VideoError::UnsupportedCodec`] instead of failing to boot.

use std::time::Duration;

use crate::VideoError;
use crate::container::{ClipKind, probe};
use crate::stream::VideoStream;

pub mod bink_stream;
pub mod entry;
pub mod streams;

pub use bink_stream::BinkVideoStream;
pub use entry::{VideoEntry, VideoSource};
pub use streams::SageVideoStream;

/// The port's `VideoPlayer`: movie registry plus open streams.
pub struct VideoPlayer {
    videos: Vec<VideoEntry>,
    streams: Vec<Box<dyn VideoStream>>,
    volume: f32,
    focused: bool,
    initialized: bool,
    language: String,
    mod_dir: Option<String>,
    audio_provider_valid: bool,
}

impl Default for VideoPlayer {
    /// The default player is a constructed one: initialized, focused, at full volume.
    fn default() -> Self {
        Self::new()
    }
}

impl VideoPlayer {
    /// Creates a player with the upstream default speech volume and an unfocused window state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            videos: Vec::new(),
            streams: Vec::new(),
            volume: 1.0,
            focused: true,
            initialized: true,
            language: "english".to_owned(),
            mod_dir: None,
            audio_provider_valid: true,
        }
    }

    /// Marks the subsystem initialized (`init`); a player that is not initialized refuses streams.
    pub fn init(&mut self) {
        self.initialized = true;
    }

    /// Stops and drops every stream, keeping the movie registry (`reset`).
    pub fn reset(&mut self) {
        self.streams.clear();
    }

    /// Closes the player (`deinit`).
    pub fn deinit(&mut self) {
        self.streams.clear();
        self.initialized = false;
    }

    /// Whether the subsystem is initialized.
    #[must_use]
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Registers a movie the shell may request.
    pub fn add_video(&mut self, entry: VideoEntry) {
        self.videos.push(entry);
    }

    /// Removes a registered movie.
    pub fn remove_video(&mut self, internal_name: &str) {
        self.videos
            .retain(|entry| !entry.internal_name.eq_ignore_ascii_case(internal_name));
    }

    /// Number of registered movies.
    #[must_use]
    pub fn num_videos(&self) -> usize {
        self.videos.len()
    }

    /// Looks a movie up by internal name (`getVideo(movieTitle)`).
    #[must_use]
    pub fn video(&self, internal_name: &str) -> Option<&VideoEntry> {
        self.videos
            .iter()
            .find(|entry| entry.internal_name.eq_ignore_ascii_case(internal_name))
    }

    /// Looks a movie up by index (`getVideo(index)`).
    #[must_use]
    pub fn video_at(&self, index: usize) -> Option<&VideoEntry> {
        self.videos.get(index)
    }

    /// Speech volume the movie audio uses (`setVolume`); pushed to every open stream.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
        for stream in &mut self.streams {
            stream.set_audio_volume(self.volume);
        }
    }

    /// Current movie volume.
    #[must_use]
    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Pauses frame advancement while another window has focus (`loseFocus`).
    pub fn lose_focus(&mut self) {
        self.focused = false;
    }

    /// Resumes frame advancement (`regainFocus`).
    pub fn regain_focus(&mut self) {
        self.focused = true;
    }

    /// Whether the player is advancing frames.
    #[must_use]
    pub fn is_focused(&self) -> bool {
        self.focused
    }

    /// Sets the language directory used by [`Self::movie_candidates`]
    /// (upstream's `GetRegistryLanguage`).
    pub fn set_language(&mut self, language: impl Into<String>) {
        let language = language.into();
        let language = language.trim_matches(['\\', '/']);
        if !language.is_empty() {
            language.clone_into(&mut self.language);
        }
    }

    /// The language directory used for localized movie paths.
    #[must_use]
    pub fn language(&self) -> &str {
        &self.language
    }

    /// Sets the mod directory prefix tried before the language path
    /// (upstream's `TheGlobalData->m_modDir`), or clears it with `None`.
    pub fn set_mod_dir(&mut self, mod_dir: Option<String>) {
        self.mod_dir = mod_dir.map(|dir| {
            dir.trim_end_matches(['\\', '/']).to_owned()
        });
    }

    /// The mod directory prefix, if one is set.
    #[must_use]
    pub fn mod_dir(&self) -> Option<&str> {
        self.mod_dir.as_deref()
    }

    /// Candidate paths for a registered movie filename, in upstream `open` order:
    /// `<mod>/Data/Movies/<stem>.bik`, `Data/<language>/Movies/<stem>.bik`, then
    /// `Data/Movies/<stem>.bik`, where the stem is the filename without a `.bik` or
    /// `.sagevid` extension (the `Video.ini` stems carry no extension upstream).
    ///
    /// Ported from: `Core/GameEngineDevice/Source/VideoDevice/Bink/BinkVideoPlayer.cpp`
    /// (`BinkVideoPlayer::open`, the `VIDEO_LANG_PATH_FORMAT`/`VIDEO_PATH`/`VIDEO_EXT`
    /// constants).
    #[must_use]
    pub fn movie_candidates(&self, filename: &str) -> Vec<String> {
        let stem = movie_stem(filename);
        let mut candidates = Vec::with_capacity(3);
        if let Some(mod_dir) = &self.mod_dir {
            candidates.push(format!("{mod_dir}/Data/Movies/{stem}.bik"));
        }
        candidates.push(format!("Data/{}/Movies/{stem}.bik", self.language));
        candidates.push(format!("Data/Movies/{stem}.bik"));
        candidates
    }

    /// Reads a registered movie through [`Self::movie_candidates`], falling back to the
    /// filename exactly as registered (the port's own clips keep their paths).
    fn read_movie(
        &self,
        source: &dyn VideoSource,
        entry: &VideoEntry,
    ) -> Result<Vec<u8>, VideoError> {
        for candidate in self.movie_candidates(&entry.filename) {
            if let Some(bytes) = source.read(&candidate) {
                return Ok(bytes);
            }
        }
        source
            .read(&entry.filename)
            .ok_or_else(|| VideoError::MissingFile(entry.filename.clone()))
    }

    /// Number of open streams.
    #[must_use]
    pub fn stream_count(&self) -> usize {
        self.streams.len()
    }

    /// Services every open stream (`update`).
    pub fn update(&mut self, elapsed: Duration) {
        if !self.focused {
            return;
        }
        for stream in &mut self.streams {
            stream.update(elapsed);
        }
    }

    /// Whether any stream still has frames to present.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.streams.iter().any(|stream| !stream.is_finished())
    }

    /// First open stream (`firstStream`).
    pub fn first_stream(&mut self) -> Option<&mut Box<dyn VideoStream>> {
        self.streams.first_mut()
    }

    /// The stream at `index` in open order (the list `next()` walks upstream).
    pub fn stream_at(&mut self, index: usize) -> Option<&mut Box<dyn VideoStream>> {
        self.streams.get_mut(index)
    }

    /// The stream after `index`, upstream's `next()` step.
    pub fn next_stream(&mut self, index: usize) -> Option<&mut Box<dyn VideoStream>> {
        self.streams.get_mut(index + 1)
    }

    /// Closes and removes the stream at `index`; returns whether one was there.
    pub fn close_stream(&mut self, index: usize) -> bool {
        if let Some(stream) = self.streams.get_mut(index) {
            stream.close();
        }
        if index < self.streams.len() {
            self.streams.remove(index);
            true
        } else {
            false
        }
    }

    /// Notifies the player that the audio provider appeared or went away
    /// (`notifyVideoPlayerOfNewProvider`): losing the provider suspends every
    /// stream's audio (upstream releases the Miles handle and clears the Bink
    /// sound track); regaining it resumes output at the stored volume.
    pub fn notify_video_player_of_new_provider(&mut self, now_has_valid: bool) {
        self.audio_provider_valid = now_has_valid;
        for stream in &mut self.streams {
            stream.set_audio_suspended(!now_has_valid);
        }
    }

    /// Whether movie audio currently has a provider to play through.
    #[must_use]
    pub fn audio_provider_valid(&self) -> bool {
        self.audio_provider_valid
    }

    /// Closes every open stream (`closeAllStreams`).
    pub fn close_all_streams(&mut self) {
        self.streams.clear();
    }

    /// Opens the movie with this internal name for playback (`open`).
    ///
    /// # Errors
    ///
    /// Returns [`VideoError::UnknownVideo`] when the name is not registered,
    /// [`VideoError::NotInitialized`] after [`Self::deinit`], or the probe error when the file is
    /// neither a Bink movie nor a port clip.
    pub fn open(
        &mut self,
        source: &dyn VideoSource,
        internal_name: &str,
    ) -> Result<&mut (dyn VideoStream + '_), VideoError> {
        if !self.initialized {
            return Err(VideoError::NotInitialized);
        }
        let entry = self
            .video(internal_name)
            .cloned()
            .ok_or_else(|| VideoError::UnknownVideo(internal_name.to_owned()))?;
        let bytes = self.read_movie(source, &entry)?;
        let mut stream: Box<dyn VideoStream> = match probe(&bytes)? {
            ClipKind::Sage(clip) => {
                Box::new(SageVideoStream::new(entry.internal_name.clone(), clip))
            }
            ClipKind::Bink(_) => Box::new(BinkVideoStream::from_bytes(
                entry.internal_name.clone(),
                bytes,
            )?),
        };
        // Upstream applies the current speech volume when a stream is created.
        stream.set_audio_volume(self.volume);
        stream.set_audio_suspended(!self.audio_provider_valid);
        self.streams.push(stream);
        let last = self.streams.len() - 1;
        Ok(self.streams[last].as_mut())
    }

    /// Loads a movie for playback (`load`). Upstream's `load` and `open` share one body
    /// (both pass `BINKPRELOADALL`); here the movie bytes are retained in memory by the
    /// stream either way, so loading is opening.
    ///
    /// # Errors
    ///
    /// Propagates the [`Self::open`] errors.
    pub fn load(
        &mut self,
        source: &dyn VideoSource,
        internal_name: &str,
    ) -> Result<&mut (dyn VideoStream + '_), VideoError> {
        self.open(source, internal_name)
    }

    /// Whether a movie can be presented right now: registered, readable, and probed.
    ///
    /// # Errors
    ///
    /// Propagates the [`Self::open`] errors.
    pub fn can_open(
        &self,
        source: &dyn VideoSource,
        internal_name: &str,
    ) -> Result<ClipKind, VideoError> {
        let entry = self
            .video(internal_name)
            .ok_or_else(|| VideoError::UnknownVideo(internal_name.to_owned()))?;
        let bytes = self.read_movie(source, entry)?;
        probe(&bytes)
    }
}

/// The filename without a trailing `.bik`/`.sagevid` extension, for path resolution.
fn movie_stem(filename: &str) -> &str {
    let lower = filename.to_ascii_lowercase();
    for extension in [".sagevid", ".bik"] {
        if lower.ends_with(extension) {
            return &filename[..filename.len() - extension.len()];
        }
    }
    filename
}
