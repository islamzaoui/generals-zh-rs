//! Container probing for the video adapters.
//!
//! Ported from: `Core/GameEngineDevice/Source/VideoDevice/Bink/BinkVideoPlayer.cpp` for what the
//! player needs from a Bink handle (`BinkGetSummary`, `BinkGetFrameBuffersInfo`), and
//! `Core/GameEngine/Include/GameClient/VideoPlayer.h` for the `Video` record the shell reports.
//!
//! Two containers are recognised:
//!
//! * **Bink** (`.bik`): the retail intro and briefing movies. The full header is parsed — frame
//!   dimensions, frame count, frame rate, video flags, and the audio track tables — and frames
//!   decode through the pure-Rust `infinitier_bik_decoder` crate (see the crate-level spike
//!   notes); the licensed `binkw32` decoder is never used.
//! * **`SAGEVID`** (`.sagevid`): the port's own uncompressed RGBA clip container, used as the Bink
//!   replacement for anything the port ships itself and for the decoder tests. Every frame is a
//!   length-prefixed RGBA bitmap, which keeps the adapter's playback path fully exercised without a
//!   third-party codec.

use crate::VideoError;

/// Magic bytes of the port's own clip container.
pub const SAGE_VIDEO_MAGIC: [u8; 8] = *b"SAGEVID\0";

/// One audio track from a Bink header's track tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinkAudioTrack {
    /// Sample rate in Hz.
    pub sample_rate: u16,
    /// Raw track flags: `0x1000` selects the DCT audio codec (clear = RDFT), `0x2000` stereo.
    pub flags: u16,
}

impl BinkAudioTrack {
    /// Flag bit selecting the DCT audio codec over the RDFT one.
    pub const FLAG_USE_DCT: u16 = 0x1000;
    /// Flag bit marking a stereo track.
    pub const FLAG_STEREO: u16 = 0x2000;

    /// Whether the track uses DCT-based Bink audio.
    #[must_use]
    pub fn uses_dct(&self) -> bool {
        self.flags & Self::FLAG_USE_DCT != 0
    }

    /// Channel count from the stereo flag.
    #[must_use]
    pub fn channels(&self) -> u16 {
        if self.flags & Self::FLAG_STEREO != 0 {
            2
        } else {
            1
        }
    }
}

/// Header of a Bink movie.
///
/// Layout (little-endian), matching the `FFmpeg` demuxer in upstream's
/// `Core/GameEngineDevice/Source/VideoDevice/``FFmpeg``/``FFmpeg``VideoPlayer.cpp` backend:
/// signature, file size (stored minus 8), frame count, largest frame, a duplicate
/// frame-count word, width, height, fps numerator/denominator, video flags, and the
/// audio track count, followed by the per-track tables and the frame index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinkHeader {
    /// Bink version letter from the file magic (`b`, `f`, `g`, `h`, `i`, or `k`).
    pub version: u8,
    /// Total file size in bytes (the stored field plus 8).
    pub file_size: u32,
    /// Number of frames.
    pub frame_count: u32,
    /// Largest compressed frame size.
    pub largest_frame: u32,
    /// Frame rate numerator.
    pub frame_rate_numerator: u32,
    /// Frame rate denominator.
    pub frame_rate_denominator: u32,
    /// Encoder flags (`0x0010_0000` alpha plane, `0x0002_0000` grayscale).
    pub flags: u32,
    /// Frame width.
    pub width: u32,
    /// Frame height.
    pub height: u32,
    /// Audio tracks in file order; empty for a video-only movie.
    pub audio_tracks: Vec<BinkAudioTrack>,
}

impl BinkHeader {
    /// Bytes the parser needs before it can describe the movie.
    pub const MINIMUM_SIZE: usize = 44;
    /// Most frames accepted, mirroring the `FFmpeg` demuxer's anti-DoS limit.
    pub const MAX_FRAMES: u32 = 1_000_000;
    /// Most audio tracks accepted (the demuxer's limit).
    pub const MAX_AUDIO_TRACKS: u32 = 256;
    /// Largest accepted frame dimension.
    pub const MAX_DIMENSION: u32 = 32_768;
    /// Video flag bit: an alpha plane is present.
    pub const FLAG_ALPHA: u32 = 0x0010_0000;
    /// Video flag bit: grayscale only.
    pub const FLAG_GRAY: u32 = 0x0002_0000;

    /// Parses a Bink 1 header, including the audio track tables.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError::Decode`] for a short file, a wrong or unsupported signature, or a
    /// header whose fields describe an impossible movie (no frames, a frame larger than the
    /// file, zero dimensions or frame rate, or too many audio tracks).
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
        if !matches!(version, b'b' | b'f' | b'g' | b'h' | b'i' | b'k') {
            return Err(VideoError::Decode(format!(
                "unsupported Bink version byte 0x{version:02X}"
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
        let file_size = read(4)
            .checked_add(8)
            .ok_or_else(|| VideoError::Decode("Bink file size overflows".to_owned()))?;
        let frame_count = read(8);
        let largest_frame = read(12);
        let width = read(20);
        let height = read(24);
        let frame_rate_numerator = read(28);
        let frame_rate_denominator = read(32);
        let flags = read(36);
        let num_tracks = read(40);
        if frame_count == 0 || frame_count > Self::MAX_FRAMES {
            return Err(VideoError::Decode(format!(
                "Bink header describes {frame_count} frames (limit {})",
                Self::MAX_FRAMES
            )));
        }
        if largest_frame > file_size {
            return Err(VideoError::Decode(
                "Bink largest frame exceeds the file size".to_owned(),
            ));
        }
        if width == 0 || width > Self::MAX_DIMENSION || height == 0 || height > Self::MAX_DIMENSION
        {
            return Err(VideoError::Decode(format!(
                "Bink dimensions {width}x{height} are unusable"
            )));
        }
        if frame_rate_numerator == 0 || frame_rate_denominator == 0 {
            return Err(VideoError::Decode(
                "Bink frame rate has a zero part".to_owned(),
            ));
        }
        if num_tracks > Self::MAX_AUDIO_TRACKS {
            return Err(VideoError::Decode(format!(
                "Bink header describes {num_tracks} audio tracks (limit {})",
                Self::MAX_AUDIO_TRACKS
            )));
        }
        // Revision 'k' carries one extra word after the track count (the `FFmpeg` demuxer's
        // "unknown new field"); the per-track tables follow it.
        let mut offset = Self::MINIMUM_SIZE;
        if version == b'k' {
            offset += 4;
        }
        let tracks = usize::try_from(num_tracks).unwrap_or(0);
        let tables_end = offset
            .checked_add(tracks * 12)
            .ok_or_else(|| VideoError::Decode("Bink audio tables overflow".to_owned()))?;
        if bytes.len() < tables_end {
            return Err(VideoError::Decode(
                "Bink audio track tables are truncated".to_owned(),
            ));
        }
        offset += tracks * 4; // per-track maximum-decoded-size words
        let mut audio_tracks = Vec::with_capacity(tracks);
        for _ in 0..tracks {
            let sample_rate = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
            let track_flags = u16::from_le_bytes([bytes[offset + 2], bytes[offset + 3]]);
            offset += 4;
            audio_tracks.push(BinkAudioTrack {
                sample_rate,
                flags: track_flags,
            });
        }
        Ok(Self {
            version,
            file_size,
            frame_count,
            largest_frame,
            frame_rate_numerator,
            frame_rate_denominator,
            flags,
            width,
            height,
            audio_tracks,
        })
    }

    /// Whether the video carries an alpha plane.
    #[must_use]
    pub fn has_alpha(&self) -> bool {
        self.flags & Self::FLAG_ALPHA != 0
    }

    /// Whether the video is grayscale only.
    #[must_use]
    pub fn is_gray(&self) -> bool {
        self.flags & Self::FLAG_GRAY != 0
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

    /// Encodes RGBA frames into a `SAGEVID` clip (the layout [`Self::parse`] reads).
    ///
    /// # Errors
    ///
    /// Returns [`VideoError::Decode`] for zero dimensions, a zero frame rate, no frames, or
    /// a frame shorter than `width * height * 4`.
    pub fn encode(
        width: u32,
        height: u32,
        frame_rate_numerator: u32,
        frame_rate_denominator: u32,
        frames: &[Vec<u8>],
    ) -> Result<Vec<u8>, VideoError> {
        if width == 0 || height == 0 || frames.is_empty() {
            return Err(VideoError::Decode(
                "SAGEVID clip needs dimensions and at least one frame".to_owned(),
            ));
        }
        if frame_rate_numerator == 0 || frame_rate_denominator == 0 {
            return Err(VideoError::Decode(
                "SAGEVID frame rate has a zero part".to_owned(),
            ));
        }
        let frame_bytes = usize::try_from(width)
            .ok()
            .and_then(|width| width.checked_mul(usize::try_from(height).ok()?))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(VideoError::Decode("SAGEVID dimensions overflow".to_owned()))?;
        let mut bytes = Vec::with_capacity(
            SageClipHeader::SIZE
                + frames.len() * (frame_bytes + 4),
        );
        bytes.extend_from_slice(&SAGE_VIDEO_MAGIC);
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        bytes.extend_from_slice(&width.to_le_bytes());
        bytes.extend_from_slice(&height.to_le_bytes());
        bytes.extend_from_slice(&frame_rate_numerator.to_le_bytes());
        bytes.extend_from_slice(&frame_rate_denominator.to_le_bytes());
        bytes.extend_from_slice(
            &u32::try_from(frames.len()).unwrap_or(u32::MAX).to_le_bytes(),
        );
        for frame in frames {
            if frame.len() < frame_bytes {
                return Err(VideoError::Decode(format!(
                    "SAGEVID frame of {} bytes is short for {width}x{height} RGBA",
                    frame.len()
                )));
            }
            bytes.extend_from_slice(
                &u32::try_from(frame_bytes).unwrap_or(u32::MAX).to_le_bytes(),
            );
            bytes.extend_from_slice(&frame[..frame_bytes]);
        }
        Ok(bytes)
    }
}

/// What a byte buffer turned out to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipKind {
    /// A Bink movie with a parsed header.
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

    /// Whether this build can decode the clip's frames.
    #[must_use]
    pub fn decodable(&self) -> bool {
        match self {
            Self::Bink(header) => {
                matches!(header.version, b'b' | b'f' | b'g' | b'h' | b'i' | b'k')
            }
            Self::Sage(_) => true,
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
