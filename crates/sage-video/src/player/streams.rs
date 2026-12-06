//! The stream adapters behind the `VideoStream` trait.
//!
//! Ported from: `Core/GameEngineDevice/Source/VideoDevice/Bink/BinkVideoPlayer.cpp`
//! (`BinkVideoStream::frameRender`/`frameNext`/`frameGoto`) and
//! `Core/GameEngine/Include/GameClient/VideoPlayer.h` (the stream list).
//!
//! A `SAGEVID` clip gets a working decoder, and a Bink movie gets a metadata-only stream that
//! reports [`crate::VideoError::UnsupportedCodec`] when a frame is requested — the same outcome
//! as the C++ build without a Bink provider, where `notifyVideoPlayerOfNewProvider(false)`
//! disables playback.

use std::time::Duration;

use crate::VideoError;
use crate::stream::{VideoBuffer, VideoFrame, VideoStream};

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
