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
        let bytes = source
            .read(&entry.filename)
            .ok_or_else(|| VideoError::MissingFile(entry.filename.clone()))?;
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
        self.streams.push(stream);
        let last = self.streams.len() - 1;
        Ok(self.streams[last].as_mut())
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
        let bytes = source
            .read(&entry.filename)
            .ok_or_else(|| VideoError::MissingFile(entry.filename.clone()))?;
        probe(&bytes)
    }
}
