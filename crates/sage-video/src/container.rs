//! Container probing for the video adapters.
//!
//! Ported from: `Core/GameEngineDevice/Source/VideoDevice/Bink/BinkVideoPlayer.cpp` for what the
//! player needs from a Bink handle (`BinkGetSummary`, `BinkGetFrameBuffersInfo`), and
//! `Core/GameEngine/Include/GameClient/VideoPlayer.h` for the `Video` record the shell reports.
//!
//! Two containers are recognised:
//!
//! * **Bink** (`.bik`): the retail intro and briefing movies. Only the header is parsed — frame
//!   dimensions, frame count, and frame rate — because the Bink codec itself needs the licensed
//!   `binkw32` decoder. A stream opened on one reports [`crate::VideoError::UnsupportedCodec`] when
//!   a frame is requested, so the shell skips the movie instead of failing to boot.
//! * **`SAGEVID`** (`.sagevid`): the port's own uncompressed RGBA clip container, used as the Bink
//!   replacement for anything the port ships itself and for the decoder tests. Every frame is a
//!   length-prefixed RGBA bitmap, which keeps the adapter's playback path fully exercised without a
//!   third-party codec.

use crate::VideoError;

/// Magic bytes of the port's own clip container.
pub const SAGE_VIDEO_MAGIC: [u8; 8] = *b"SAGEVID\0";

/// Header of a Bink movie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinkHeader {
    /// Bink version letter from the file magic (`b` through `k`).
    pub version: u8,
    /// Total file size the encoder recorded.
    pub file_size: u32,
    /// Number of frames.
    pub frame_count: u32,
    /// Largest compressed frame size.
    pub largest_frame: u32,
    /// Frame rate numerator.
    pub frame_rate_numerator: u32,
    /// Frame rate denominator.
    pub frame_rate_denominator: u32,
    /// Encoder flags.
    pub flags: u32,
    /// Frame width.
    pub width: u32,
    /// Frame height.
    pub height: u32,
}

impl BinkHeader {
    /// Bytes the parser needs before it can describe the movie.
    pub const MINIMUM_SIZE: usize = 36;

    /// Parses a Bink 1 header.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError::Decode`] for a short file, a wrong magic, or a header that describes
    /// no frames.
    pub fn parse(bytes: &[u8]) -> Result<Self, VideoError> {
        if bytes.len() < Self::MINIMUM_SIZE {
            return Err(VideoError::Decode(format!(
                "Bink header needs {} bytes, file has {}",
                Self::MINIMUM_SIZE,
                bytes.len()
            )));
        }
        if &bytes[0..3] != b"BIK" {
            return Err(VideoError::Decode("missing 'BIK' magic".to_owned()));
        }
        let version = bytes[3];
        if !version.is_ascii_lowercase() {
            return Err(VideoError::Decode(format!(
                "unknown Bink version byte 0x{version:02X}"
            )));
        }
        let read = |offset: usize| -> u32 {
            u32::from_le_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ])
        };
        let header = Self {
            version,
            file_size: read(4),
            frame_count: read(8),
            largest_frame: read(12),
            frame_rate_numerator: read(16),
            frame_rate_denominator: read(20),
            flags: read(24),
            width: read(28),
            height: read(32),
        };
        if header.frame_count == 0 || header.width == 0 || header.height == 0 {
            return Err(VideoError::Decode(
                "Bink header describes an empty movie".to_owned(),
            ));
        }
        Ok(header)
    }

    /// Frames per second, or `0.0` for an unusable rate pair.
    #[must_use]
    pub fn frames_per_second(&self) -> f32 {
        if self.frame_rate_denominator == 0 {
            return 0.0;
        }
        // Rates are small integers (typically 15 or 30 over 1), so this is exact.
        #[allow(clippy::cast_precision_loss)]
        let numerator = self.frame_rate_numerator as f32;
        #[allow(clippy::cast_precision_loss)]
        let denominator = self.frame_rate_denominator as f32;
        numerator / denominator
    }
}

/// Header of the port's own clip container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SageClipHeader {
    /// Container version; only `1` is understood.
    pub version: u16,
    /// Frame width.
    pub width: u32,
    /// Frame height.
    pub height: u32,
    /// Frame rate numerator.
    pub frame_rate_numerator: u32,
    /// Frame rate denominator.
    pub frame_rate_denominator: u32,
    /// Number of frames.
    pub frame_count: u32,
}

impl SageClipHeader {
    /// Header size in bytes.
    pub const SIZE: usize = 8 + 2 + 2 + 4 * 5;

    /// Frames per second, or `0.0` for an unusable rate pair.
    #[must_use]
    pub fn frames_per_second(&self) -> f32 {
        if self.frame_rate_denominator == 0 {
            return 0.0;
        }
        #[allow(clippy::cast_precision_loss)]
        let numerator = self.frame_rate_numerator as f32;
        #[allow(clippy::cast_precision_loss)]
        let denominator = self.frame_rate_denominator as f32;
        numerator / denominator
    }
}

/// A parsed port clip: header plus its RGBA frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SageClip {
    /// Container header.
    pub header: SageClipHeader,
    /// Frames in presentation order, each `width * height * 4` bytes.
    pub frames: Vec<Vec<u8>>,
}

impl SageClip {
    /// Parses a port clip.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError::Decode`] for a truncated or inconsistent file.
    pub fn parse(bytes: &[u8]) -> Result<Self, VideoError> {
        if bytes.len() < SageClipHeader::SIZE {
            return Err(VideoError::Decode("SAGEVID header is truncated".to_owned()));
        }
        if bytes[0..8] != SAGE_VIDEO_MAGIC {
            return Err(VideoError::Decode("missing SAGEVID magic".to_owned()));
        }
        let read_u32 = |offset: usize| -> u32 {
            u32::from_le_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
            ])
        };
        let header = SageClipHeader {
            version: u16::from_le_bytes([bytes[8], bytes[9]]),
            width: read_u32(12),
            height: read_u32(16),
            frame_rate_numerator: read_u32(20),
            frame_rate_denominator: read_u32(24),
            frame_count: read_u32(28),
        };
        if header.version != 1 {
            return Err(VideoError::Decode(format!(
                "unsupported SAGEVID version {}",
                header.version
            )));
        }
        if header.width == 0 || header.height == 0 || header.frame_count == 0 {
            return Err(VideoError::Decode(
                "SAGEVID clip describes no pixels".to_owned(),
            ));
        }
        let frame_bytes = usize::try_from(header.width)
            .ok()
            .and_then(|width| width.checked_mul(usize::try_from(header.height).ok()?))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(VideoError::Decode("SAGEVID dimensions overflow".to_owned()))?;

        let mut frames = Vec::with_capacity(usize::try_from(header.frame_count).unwrap_or(0));
        let mut offset = SageClipHeader::SIZE;
        for _ in 0..header.frame_count {
            if offset + 4 > bytes.len() {
                return Err(VideoError::Decode(
                    "SAGEVID frame table is truncated".to_owned(),
                ));
            }
            let length = read_u32(offset) as usize;
            offset += 4;
            if length < frame_bytes || offset + length > bytes.len() {
                return Err(VideoError::Decode(format!(
                    "SAGEVID frame of {length} bytes does not fit"
                )));
            }
            frames.push(bytes[offset..offset + length].to_vec());
            offset += length;
        }
        Ok(Self { header, frames })
    }
}

/// What a byte buffer turned out to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipKind {
    /// A Bink movie; metadata only.
    Bink(BinkHeader),
    /// A port clip with decodable frames.
    Sage(SageClip),
}

impl ClipKind {
    /// Frame width.
    #[must_use]
    pub fn width(&self) -> u32 {
        match self {
            Self::Bink(header) => header.width,
            Self::Sage(clip) => clip.header.width,
        }
    }

    /// Frame height.
    #[must_use]
    pub fn height(&self) -> u32 {
        match self {
            Self::Bink(header) => header.height,
            Self::Sage(clip) => clip.header.height,
        }
    }

    /// Total frames.
    #[must_use]
    pub fn frame_count(&self) -> u32 {
        match self {
            Self::Bink(header) => header.frame_count,
            Self::Sage(clip) => clip.header.frame_count,
        }
    }

    /// Frames per second.
    #[must_use]
    pub fn frames_per_second(&self) -> f32 {
        match self {
            Self::Bink(header) => header.frames_per_second(),
            Self::Sage(clip) => clip.header.frames_per_second(),
        }
    }
}

/// Identifies a clip by its magic bytes.
///
/// # Errors
///
/// Returns [`VideoError::Decode`] when neither container matches.
pub fn probe(bytes: &[u8]) -> Result<ClipKind, VideoError> {
    if bytes.len() >= SAGE_VIDEO_MAGIC.len() && bytes[0..8] == SAGE_VIDEO_MAGIC {
        return Ok(ClipKind::Sage(SageClip::parse(bytes)?));
    }
    if bytes.len() >= 3 && &bytes[0..3] == b"BIK" {
        return Ok(ClipKind::Bink(BinkHeader::parse(bytes)?));
    }
    Err(VideoError::Decode(
        "unrecognised video container; expected Bink ('BIK') or SAGEVID".to_owned(),
    ))
}
