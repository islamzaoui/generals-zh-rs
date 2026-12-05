//! Video player and the two stream adapters.
//!
//! Ported from: `Core/GameEngineDevice/Source/VideoDevice/Bink/BinkVideoPlayer.cpp`
//! (`VideoPlayer::init`/`update`/`open`/`load`/`closeAllStreams`/`loseFocus`/`regainFocus`,
//! `BinkVideoStream::frameRender`/`frameNext`/`frameGoto`) and
//! `Core/GameEngine/Include/GameClient/VideoPlayer.h` (the `Video` record and the stream list).
//!
//! `VideoPlayer` owns the registry of movies the shell can request (filled from the `Video` INI
//! table) and the list of open streams. Opening probes the file: a `SAGEVID` clip gets a working
//! decoder, and a Bink movie gets a metadata-only stream that reports
//! [`VideoError::UnsupportedCodec`] when a frame is requested — the same outcome as the C++ build
//! without a Bink provider, where `notifyVideoPlayerOfNewProvider(false)` disables playback.

use std::time::Duration;

use crate::VideoError;
use crate::container::{ClipKind, probe};
use crate::stream::{VideoBuffer, VideoFrame, VideoStream};

/// One `Video` record from the INI table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoEntry {
    /// Internal name the shell requests (`Video <name>`).
    pub internal_name: String,
    /// File on disk, relative to the game data root.
    pub filename: String,
    /// Authoring comment carried from the INI.
    pub comment: String,
}

impl VideoEntry {
    /// Builds an entry.
    #[must_use]
    pub fn new(
        internal_name: impl Into<String>,
        filename: impl Into<String>,
        comment: impl Into<String>,
    ) -> Self {
        Self {
            internal_name: internal_name.into(),
            filename: filename.into(),
            comment: comment.into(),
        }
    }
}

/// Where the player reads movie bytes from.
pub trait VideoSource {
    /// Reads a virtual path from the mounted assets.
    fn read(&self, virtual_path: &str) -> Option<Vec<u8>>;
}

impl VideoSource for sage_vfs::VirtualFileSystem {
    fn read(&self, virtual_path: &str) -> Option<Vec<u8>> {
        self.read(virtual_path).ok().flatten()
    }
}

/// A `SAGEVID` stream; the port's working decoder.
pub struct SageVideoStream {
    name: String,
    clip: crate::container::SageClip,
    frame_index: usize,
    elapsed: Duration,
    frame_period: Duration,
    ready: bool,
    decoded: Option<VideoFrame>,
}

impl SageVideoStream {
    /// Wraps a parsed clip.
    #[must_use]
    pub fn new(name: impl Into<String>, clip: crate::container::SageClip) -> Self {
        let frames_per_second = clip.header.frames_per_second();
        let frame_period = if frames_per_second > 0.0 {
            Duration::from_secs_f32(1.0 / frames_per_second)
        } else {
            Duration::from_millis(33)
        };
        Self {
            name: name.into(),
            clip,
            frame_index: 0,
            elapsed: Duration::ZERO,
            frame_period,
            ready: true,
            decoded: None,
        }
    }
}

impl VideoStream for SageVideoStream {
    fn name(&self) -> &str {
        &self.name
    }

    fn update(&mut self, elapsed: Duration) {
        if self.ready {
            return;
        }
        self.elapsed += elapsed;
        if self.elapsed >= self.frame_period {
            self.elapsed = Duration::ZERO;
            self.ready = true;
        }
    }

    fn is_frame_ready(&self) -> bool {
        self.ready
    }

    fn frame_decompress(&mut self) -> Result<(), VideoError> {
        let Some(frame) = self.clip.frames.get(self.frame_index) else {
            return Err(VideoError::SeekOutOfRange {
                index: i32::try_from(self.frame_index).unwrap_or(i32::MAX),
                count: i32::try_from(self.clip.frames.len()).unwrap_or(i32::MAX),
            });
        };
        self.decoded = Some(VideoFrame::new(
            self.clip.header.width,
            self.clip.header.height,
            frame.clone(),
        )?);
        Ok(())
    }

    fn frame_render(&self, buffer: &mut VideoBuffer) -> Result<(), VideoError> {
        let Some(frame) = self.decoded.as_ref() else {
            return Err(VideoError::Decode(
                "frame has not been decompressed yet".to_owned(),
            ));
        };
        buffer.blit_rgba(frame.width, frame.height, &frame.pixels)
    }

    fn frame_next(&mut self) {
        self.ready = false;
        self.decoded = None;
        if self.frame_index + 1 < self.clip.frames.len() {
            self.frame_index += 1;
        }
    }

    fn frame_index(&self) -> i32 {
        i32::try_from(self.frame_index).unwrap_or(i32::MAX)
    }

    fn frame_count(&self) -> i32 {
        i32::try_from(self.clip.frames.len()).unwrap_or(i32::MAX)
    }

    fn frame_goto(&mut self, index: i32) -> Result<(), VideoError> {
        let count = self.clip.frames.len();
        let Ok(index) = usize::try_from(index) else {
            return Err(VideoError::SeekOutOfRange {
                index,
                count: i32::try_from(count).unwrap_or(i32::MAX),
            });
        };
        if index >= count {
            return Err(VideoError::SeekOutOfRange {
                index: i32::try_from(index).unwrap_or(i32::MAX),
                count: i32::try_from(count).unwrap_or(i32::MAX),
            });
        }
        self.frame_index = index;
        self.decoded = None;
        self.ready = true;
        Ok(())
    }

    fn width(&self) -> u32 {
        self.clip.header.width
    }

    fn height(&self) -> u32 {
        self.clip.header.height
    }

    fn is_finished(&self) -> bool {
        self.frame_index + 1 >= self.clip.frames.len() && !self.ready
    }
}

/// A Bink movie stream: header metadata with no decoder behind it.
pub struct BinkVideoStream {
    name: String,
    header: crate::container::BinkHeader,
    frame_index: i32,
    elapsed: Duration,
    frame_period: Duration,
    ready: bool,
}

impl BinkVideoStream {
    /// Wraps a parsed Bink header.
    #[must_use]
    pub fn new(name: impl Into<String>, header: crate::container::BinkHeader) -> Self {
        let frames_per_second = header.frames_per_second();
        let frame_period = if frames_per_second > 0.0 {
            Duration::from_secs_f32(1.0 / frames_per_second)
        } else {
            Duration::from_millis(33)
        };
        Self {
            name: name.into(),
            header,
            frame_index: 0,
            elapsed: Duration::ZERO,
            frame_period,
            ready: true,
        }
    }
}

impl VideoStream for BinkVideoStream {
    fn name(&self) -> &str {
        &self.name
    }

    fn update(&mut self, elapsed: Duration) {
        if self.ready {
            return;
        }
        self.elapsed += elapsed;
        if self.elapsed >= self.frame_period {
            self.elapsed = Duration::ZERO;
            self.ready = true;
        }
    }

    fn is_frame_ready(&self) -> bool {
        self.ready
    }

    fn frame_decompress(&mut self) -> Result<(), VideoError> {
        Err(VideoError::UnsupportedCodec(format!(
            "Bink version '{}' needs the licensed Bink decoder ({}x{}, {} frames)",
            char::from(self.header.version),
            self.header.width,
            self.header.height,
            self.header.frame_count
        )))
    }

    fn frame_render(&self, _buffer: &mut VideoBuffer) -> Result<(), VideoError> {
        Err(VideoError::UnsupportedCodec(
            "no Bink decoder is available".to_owned(),
        ))
    }

    fn frame_next(&mut self) {
        self.ready = false;
        if self.frame_index + 1 < self.frame_count() {
            self.frame_index += 1;
        }
    }

    fn frame_index(&self) -> i32 {
        self.frame_index
    }

    fn frame_count(&self) -> i32 {
        i32::try_from(self.header.frame_count).unwrap_or(i32::MAX)
    }

    fn frame_goto(&mut self, index: i32) -> Result<(), VideoError> {
        if index < 0 || index >= self.frame_count() {
            return Err(VideoError::SeekOutOfRange {
                index,
                count: self.frame_count(),
            });
        }
        self.frame_index = index;
        self.ready = true;
        Ok(())
    }

    fn width(&self) -> u32 {
        self.header.width
    }

    fn height(&self) -> u32 {
        self.header.height
    }

    fn is_finished(&self) -> bool {
        self.frame_index + 1 >= self.frame_count() && !self.ready
    }
}

/// The port's `VideoPlayer`: movie registry plus open streams.
#[derive(Default)]
pub struct VideoPlayer {
    videos: Vec<VideoEntry>,
    streams: Vec<Box<dyn VideoStream>>,
    volume: f32,
    focused: bool,
    initialized: bool,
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

    /// Speech volume the movie audio uses (`setVolume`).
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 1.0);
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
        let stream: Box<dyn VideoStream> = match probe(&bytes)? {
            ClipKind::Sage(clip) => {
                Box::new(SageVideoStream::new(entry.internal_name.clone(), clip))
            }
            ClipKind::Bink(header) => {
                Box::new(BinkVideoStream::new(entry.internal_name.clone(), header))
            }
        };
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
