//! The port-clip stream adapter behind the `VideoStream` trait.
//!
//! Ported from: `Core/GameEngineDevice/Source/VideoDevice/Bink/BinkVideoPlayer.cpp`
//! (`BinkVideoStream::frameRender`/`frameNext`/`frameGoto`) and
//! `Core/GameEngine/Include/GameClient/VideoPlayer.h` (the stream list). The Bink adapter
//! itself lives in [`super::bink_stream`].

use std::time::Duration;

use crate::VideoError;
use crate::stream::{VideoBuffer, VideoFrame, VideoStream};

/// A `SAGEVID` stream; the port's working decoder for its own clips.
pub struct SageVideoStream {
    name: String,
    clip: crate::container::SageClip,
    frame_index: usize,
    elapsed: Duration,
    frame_period: Duration,
    ready: bool,
    decoded: Option<VideoFrame>,
    closed: bool,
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
            closed: false,
        }
    }
}

impl VideoStream for SageVideoStream {
    fn name(&self) -> &str {
        &self.name
    }

    fn update(&mut self, elapsed: Duration) {
        if self.ready || self.closed {
            return;
        }
        self.elapsed += elapsed;
        if self.elapsed >= self.frame_period {
            // Keep the remainder so long-run timing does not drift behind the frame rate.
            self.elapsed -= self.frame_period;
            self.ready = true;
        }
    }

    fn is_frame_ready(&self) -> bool {
        self.ready
    }

    fn frame_decompress(&mut self) -> Result<(), VideoError> {
        if self.closed {
            return Err(VideoError::Decode("stream is closed".to_owned()));
        }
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
        self.closed || (self.frame_index + 1 >= self.clip.frames.len() && !self.ready)
    }

    fn close(&mut self) {
        self.closed = true;
        self.decoded = None;
    }

    fn is_closed(&self) -> bool {
        self.closed
    }
}
