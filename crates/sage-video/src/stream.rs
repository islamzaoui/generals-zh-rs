//! Video buffer and stream interfaces.
//!
//! Ported from: `Core/GameEngine/Include/GameClient/VideoPlayer.h` (`VideoBuffer`,
//! `VideoStreamInterface`, `VideoStream`).
//!
//! The C++ types hand raw pointers out of `VideoBuffer::lock()`. Here the buffer owns its pixels and
//! exposes them through `bytes`/`bytes_mut`; the stream interface keeps the upstream call order
//! (`update`, `isFrameReady`, `frameDecompress`, `frameRender`, `frameNext`) so the shell's video
//! screen can drive it exactly as the C++ code does.

use std::time::Duration;

use crate::VideoError;

/// Pixel layouts, matching `VideoBuffer::Type` without the unused `TYPE_UNKNOWN`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// 24-bit RGB, one byte per channel.
    R8G8B8,
    /// 32-bit `X8R8G8B8`: three colour bytes plus an ignored byte.
    X8R8G8B8,
    /// 16-bit 5-6-5.
    R5G6B5,
    /// 16-bit 1-5-5-5.
    X1R5G5B5,
}

impl PixelFormat {
    /// Bytes per pixel.
    #[must_use]
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            Self::R8G8B8 => 3,
            Self::X8R8G8B8 => 4,
            Self::R5G6B5 | Self::X1R5G5B5 => 2,
        }
    }
}

/// A destination surface for one video frame, the safe form of `VideoBuffer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoBuffer {
    format: PixelFormat,
    width: u32,
    height: u32,
    x_position: u32,
    y_position: u32,
    pixels: Vec<u8>,
}

impl VideoBuffer {
    /// Allocates a zeroed buffer.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError::InvalidDimensions`] for a zero-sized surface or when the byte count
    /// does not fit in memory.
    pub fn new(format: PixelFormat, width: u32, height: u32) -> Result<Self, VideoError> {
        if width == 0 || height == 0 {
            return Err(VideoError::InvalidDimensions { width, height });
        }
        let pitch = usize::try_from(width)
            .ok()
            .and_then(|width| width.checked_mul(format.bytes_per_pixel()))
            .ok_or(VideoError::InvalidDimensions { width, height })?;
        let length = pitch
            .checked_mul(usize::try_from(height).unwrap_or(usize::MAX))
            .ok_or(VideoError::InvalidDimensions { width, height })?;
        Ok(Self {
            format,
            width,
            height,
            x_position: 0,
            y_position: 0,
            pixels: vec![0; length],
        })
    }

    /// Buffer pixel format.
    #[must_use]
    pub fn format(&self) -> PixelFormat {
        self.format
    }

    /// Visible width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Visible height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Bytes per row.
    #[must_use]
    pub fn pitch(&self) -> usize {
        usize::try_from(self.width).unwrap_or(0) * self.format.bytes_per_pixel()
    }

    /// Draw offset inside the destination surface, as `VideoBuffer::setPos` sets it.
    pub fn set_position(&mut self, x: u32, y: u32) {
        self.x_position = x;
        self.y_position = y;
    }

    /// Draw offset on X.
    #[must_use]
    pub fn x_position(&self) -> u32 {
        self.x_position
    }

    /// Draw offset on Y.
    #[must_use]
    pub fn y_position(&self) -> u32 {
        self.y_position
    }

    /// Reads the pixels.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.pixels
    }

    /// Writes the pixels.
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    /// Whether the surface has storage for a full frame.
    #[must_use]
    pub fn valid(&self) -> bool {
        self.pixels.len() == self.pitch() * usize::try_from(self.height).unwrap_or(0)
    }

    /// Reads one pixel as RGB, if the coordinates are inside the visible area.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 3]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let offset = usize::try_from(y).ok()? * self.pitch()
            + usize::try_from(x).ok()? * self.format.bytes_per_pixel();
        let bytes = self
            .pixels
            .get(offset..offset + self.format.bytes_per_pixel())?;
        Some(match self.format {
            PixelFormat::R8G8B8 | PixelFormat::X8R8G8B8 => [bytes[0], bytes[1], bytes[2]],
            PixelFormat::R5G6B5 => {
                let value = u16::from_le_bytes([bytes[0], bytes[1]]);
                [
                    expand(u32::from(value >> 11 & 0x1F), 5),
                    expand(u32::from(value >> 5 & 0x3F), 6),
                    expand(u32::from(value & 0x1F), 5),
                ]
            }
            PixelFormat::X1R5G5B5 => {
                let value = u16::from_le_bytes([bytes[0], bytes[1]]);
                [
                    expand(u32::from(value >> 10 & 0x1F), 5),
                    expand(u32::from(value >> 5 & 0x1F), 5),
                    expand(u32::from(value & 0x1F), 5),
                ]
            }
        })
    }

    /// Blits a decoded `RGBA` frame into this surface at the configured offset.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError::BufferTooSmall`] when the offset plus the frame does not fit.
    pub fn blit_rgba(
        &mut self,
        frame_width: u32,
        frame_height: u32,
        rgba: &[u8],
    ) -> Result<(), VideoError> {
        let expected = usize::try_from(frame_width)
            .unwrap_or(0)
            .saturating_mul(usize::try_from(frame_height).unwrap_or(0))
            .saturating_mul(4);
        if rgba.len() < expected {
            return Err(VideoError::Decode(format!(
                "frame has {} bytes, expected {expected} for {frame_width}x{frame_height} RGBA",
                rgba.len()
            )));
        }
        if self.x_position + frame_width > self.width
            || self.y_position + frame_height > self.height
        {
            return Err(VideoError::BufferTooSmall {
                needed_width: self.x_position + frame_width,
                needed_height: self.y_position + frame_height,
                width: self.width,
                height: self.height,
            });
        }
        let bpp = self.format.bytes_per_pixel();
        for row in 0..frame_height {
            for column in 0..frame_width {
                let source = (usize::try_from(row).unwrap_or(0)
                    * usize::try_from(frame_width).unwrap_or(0)
                    + usize::try_from(column).unwrap_or(0))
                    * 4;
                let destination = usize::try_from(self.y_position + row).unwrap_or(0)
                    * self.pitch()
                    + usize::try_from(self.x_position + column).unwrap_or(0) * bpp;
                let red = rgba[source];
                let green = rgba[source + 1];
                let blue = rgba[source + 2];
                match self.format {
                    PixelFormat::R8G8B8 | PixelFormat::X8R8G8B8 => {
                        self.pixels[destination] = red;
                        self.pixels[destination + 1] = green;
                        self.pixels[destination + 2] = blue;
                        if bpp == 4 {
                            self.pixels[destination + 3] = 0xFF;
                        }
                    }
                    PixelFormat::R5G6B5 => {
                        let packed = (u16::from(red >> 3) << 11)
                            | (u16::from(green >> 2) << 5)
                            | u16::from(blue >> 3);
                        self.pixels[destination..destination + 2]
                            .copy_from_slice(&packed.to_le_bytes());
                    }
                    PixelFormat::X1R5G5B5 => {
                        let packed = (u16::from(red >> 3) << 10)
                            | (u16::from(green >> 3) << 5)
                            | u16::from(blue >> 3);
                        self.pixels[destination..destination + 2]
                            .copy_from_slice(&packed.to_le_bytes());
                    }
                }
            }
        }
        Ok(())
    }
}

fn expand(value: u32, bits: u32) -> u8 {
    let maximum = (1_u32 << bits) - 1;
    u8::try_from(value * 255 / maximum).unwrap_or(255)
}

/// One decoded frame in RGBA order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFrame {
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// `width * height * 4` RGBA bytes.
    pub pixels: Vec<u8>,
}

impl VideoFrame {
    /// Builds a frame, checking the byte count.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError::Decode`] when the pixel count does not match the dimensions.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, VideoError> {
        let expected = usize::try_from(width)
            .unwrap_or(0)
            .saturating_mul(usize::try_from(height).unwrap_or(0))
            .saturating_mul(4);
        if pixels.len() < expected {
            return Err(VideoError::Decode(format!(
                "frame has {} bytes, expected {expected}",
                pixels.len()
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }
}

/// One chunk of decoded movie audio: interleaved signed 16-bit PCM samples.
///
/// This is the handoff seam between `sage-video` and the shell's audio manager: the stream
/// decodes Bink audio (upstream's `BinkSetVolume` gain already applied), and the shell plays
/// the samples through its own mixer. `sage-video` deliberately does not depend on the audio
/// crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedAudio {
    /// Sample rate in Hz.
    pub sample_rate: u32,
    /// Interleaved channel count (1 or 2).
    pub channels: u16,
    /// Interleaved s16 samples, `samples.len() / channels` per channel.
    pub samples: Vec<i16>,
}

/// A playback stream, the safe form of `VideoStreamInterface`.
pub trait VideoStream {
    /// Name of the stream as opened.
    fn name(&self) -> &str;

    /// Services timing: advances the ready flag once per frame period.
    fn update(&mut self, elapsed: Duration);

    /// Whether a decoded frame is ready to present.
    fn is_frame_ready(&self) -> bool;

    /// Decodes the current frame into the stream's frame slot.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError`] when the codec cannot produce the frame.
    fn frame_decompress(&mut self) -> Result<(), VideoError>;

    /// Copies the decoded frame into a destination surface.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError`] when no frame is decoded or the surface is too small.
    fn frame_render(&self, buffer: &mut VideoBuffer) -> Result<(), VideoError>;

    /// Advances to the next frame.
    fn frame_next(&mut self);

    /// Zero-based index of the current frame.
    fn frame_index(&self) -> i32;

    /// Total frames in the stream.
    fn frame_count(&self) -> i32;

    /// Seeks to a frame.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError::SeekOutOfRange`] when the index is not inside the stream.
    fn frame_goto(&mut self, index: i32) -> Result<(), VideoError>;

    /// Frame width.
    fn width(&self) -> u32;

    /// Frame height.
    fn height(&self) -> u32;

    /// Whether the stream played its last frame.
    fn is_finished(&self) -> bool;

    /// Takes the audio decoded with the current frame, if any.
    ///
    /// Streams without an audio track return an empty list. The default keeps the trait
    /// object-compatible for the port's own clips; the Bink stream overrides it.
    fn take_audio(&mut self) -> Vec<DecodedAudio> {
        Vec::new()
    }

    /// Pushes the player's speech volume to the stream's audio output (`setVolume`).
    fn set_audio_volume(&mut self, _volume: f32) {}

    /// Linear audio gain currently applied to handed-out samples.
    fn audio_volume(&self) -> f32 {
        1.0
    }

    /// Suspends or resumes this stream's audio output (the provider-notification path).
    fn set_audio_suspended(&mut self, _suspended: bool) {}

    /// Closes the stream (`VideoStreamInterface::close`): no more frames or audio.
    fn close(&mut self) {}

    /// Whether the stream was closed.
    fn is_closed(&self) -> bool {
        false
    }
}
