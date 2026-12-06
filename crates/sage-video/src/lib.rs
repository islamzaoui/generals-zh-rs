//! Video playback abstraction replacing Bink Video.
//!
//! Ported from: `Core/GameEngine/Include/GameClient/VideoPlayer.h` (`Video`, `VideoBuffer`,
//! `VideoStreamInterface`, `VideoPlayer`) and
//! `Core/GameEngineDevice/Source/VideoDevice/Bink/BinkVideoPlayer.cpp`.
//!
//! Layering:
//!
//! * [`stream`] holds the safe forms of `VideoBuffer` and `VideoStreamInterface`: a destination
//!   surface that can be blitted into each of the upstream pixel formats, and the stream call
//!   sequence the video screen drives.
//! * [`container`] probes a byte buffer into a Bink header or a `SAGEVID` clip; see its module
//!   documentation for why Bink playback stops at the header.
//! * [`player`] is the `VideoPlayer`: the movie registry the shell fills from the `Video` INI
//!   table, the open-stream list, focus handling, and the volume the movie audio uses.
//!
//! Deliberate deviation, recorded for Phase 3.5: Bink's frame decoder is a licensed library, so
//! `.bik` streams report [`VideoError::UnsupportedCodec`] when a frame is requested and the shell
//! skips the movie. The port's own `SAGEVID` container decodes fully and is what the video screen
//! and the tests exercise end to end.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod container;
pub mod ini;
pub mod player;
pub mod stream;

#[cfg(test)]
mod tests;

pub use container::{BinkHeader, ClipKind, SAGE_VIDEO_MAGIC, SageClip, SageClipHeader, probe};
pub use player::{BinkVideoStream, SageVideoStream, VideoEntry, VideoPlayer, VideoSource};
pub use stream::{PixelFormat, VideoBuffer, VideoFrame, VideoStream};

/// Video subsystem errors.
#[derive(Debug, thiserror::Error)]
pub enum VideoError {
    /// A stream could not be decoded.
    #[error("video decode error: {0}")]
    Decode(String),
    /// The container needs a codec this build does not link.
    #[error("unsupported video codec: {0}")]
    UnsupportedCodec(String),
    /// The requested movie is not registered.
    #[error("unknown video '{0}'")]
    UnknownVideo(String),
    /// The registered movie file is missing from the mounted assets.
    #[error("video file '{0}' is missing from the mounted assets")]
    MissingFile(String),
    /// The player was shut down with `deinit`.
    #[error("the video player is not initialized")]
    NotInitialized,
    /// A surface was requested with a zero dimension.
    #[error("invalid video surface size {width}x{height}")]
    InvalidDimensions {
        /// Requested width.
        width: u32,
        /// Requested height.
        height: u32,
    },
    /// A frame does not fit the destination surface at the configured offset.
    #[error(
        "frame needs {needed_width}x{needed_height} at the draw offset but the surface is {width}x{height}"
    )]
    BufferTooSmall {
        /// Required surface width.
        needed_width: u32,
        /// Required surface height.
        needed_height: u32,
        /// Surface width.
        width: u32,
        /// Surface height.
        height: u32,
    },
    /// A seek went outside the stream.
    #[error("frame index {index} is outside a stream of {count} frames")]
    SeekOutOfRange {
        /// Requested index.
        index: i32,
        /// Frames in the stream.
        count: i32,
    },
}
