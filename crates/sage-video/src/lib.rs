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
//! * [`container`] probes a byte buffer into a Bink header (with audio track tables) or a
//!   `SAGEVID` clip.
//! * [`player`] is the `VideoPlayer`: the movie registry the shell fills from the `Video` INI
//!   table, the open-stream list, focus handling, and the volume the movie audio uses.
//!
//! Deliberate deviation, recorded for Phase 3.5: the RAD `binkw32.dll` decoder is licensed
//! software and is not redistributed or linked here (see `Dependencies/Bink/BinkLoader.cpp` in
//! the pinned upstream for the runtime-loading pattern this port must not copy). Instead `.bik`
//! streams decode through the pure-Rust `infinitier_bik_decoder` crate (see "Bink decoder spike"
//! below), which is safe Rust with no native libraries, so it satisfies this crate's
//! `#![forbid(unsafe_code)]` and the MSVC CI build. The port's own `SAGEVID` container also
//! decodes fully and remains the format the port's tools write.
//!
//! ## Bink decoder spike (Phase 2.5)
//!
//! Candidates evaluated against the pinned upstream `FFmpeg` backend
//! (`Core/GameEngineDevice/Source/VideoDevice/FFmpeg/FFmpegVideoPlayer.cpp`):
//!
//! * **`infinitier_bik_decoder` 0.1.0 — chosen.** Pure Rust, a port of `FFmpeg` 6.1's
//!   `libavcodec/bink.c`/`binkaudio.c`: `BIKi`/`BIKf`/`BIKg`/`BIKh`/`BIKk` plus `BIKb` video, `DCT` *and* `RDFT`
//!   audio, driven from any `Read + Seek` source (a `Cursor<Vec<u8>>` over VFS bytes), sequential
//!   `next_frame` semantics matching [`VideoStream`], and BT.601 YUV→RGBA output matching the
//!   `BinkCopyToBuffer` conversions in `BinkVideoPlayer.cpp`'s `frameRender`. License
//!   GPL-3.0-or-later: the "or later" grant lets this GPL-3.0-only workspace use it under GPLv3
//!   terms, so the combined work is distributable under GPL-3.0. Prototype-verified against a
//!   hand-built synthetic `BIKi` fixture (`FFmpeg` decodes it identically) and against FATE's `BIKb`
//!   and audio-carrying `BIKi` samples.
//! * **`mercs2_bink` 0.1.1 — rejected.** MIT and clean, with a `BinkCopyToBuffer`-equivalent
//!   A8R8G8B8 converter, but `BIKi`+`DCT`-audio only; Zero Hour's movie variants (expected `BIKi`, but
//!   not certain) and `RDFT` tracks would be unsupported. It also rejects the synthetic
//!   `FFmpeg`-valid `BIKi` fixture used for this spike ("Y size 0 in a 92-byte video packet").
//! * **`ffmpeg-next` — rejected.** Mirrors the upstream `FFmpeg` backend, but the sys crate needs
//!   native `FFmpeg` libraries linked (a heavy MSVC CI burden through `ffmpeg-sys-next`) and its
//!   FFI is `unsafe`, which `sage-video` may not use (`AGENTS.md` §3 restricts `unsafe` to
//!   `sage-platform`/`sage-render`/`sage-audio`/`game-network`; this crate forbids it).
//!
//! ## Surface parity notes
//!
//! Implemented consumers: per-stream `close()` (upstream `VideoStreamInterface::close`),
//! list navigation (`stream_at`/`next_stream`, upstream's `next()` walk), `load()` (upstream's
//! `load` shares `open`'s body with `BINKPRELOADALL`; here the stream retains the movie bytes),
//! and `notify_video_player_of_new_provider` (losing the provider suspends stream audio instead
//! of releasing a Miles handle — the `kira` mediation lives in `generals-zh`).
//!
//! Deferred: video inside `.wnd` windows (upstream `WindowVideoManager.cpp` has no port yet;
//! the shell's animated-window follow-on owns it), and the Miles-specific
//! `BinkSetSoundTrack`/`initializeBinkWithMiles` calls, which have no equivalent in the
//! pure-Rust decoder path.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod container;
pub mod ini;
pub mod player;
pub mod stream;

#[cfg(test)]
mod tests;

pub use container::{
    BinkAudioTrack, BinkHeader, ClipKind, SAGE_VIDEO_MAGIC, SageClip, SageClipHeader, probe,
};
pub use player::{BinkVideoStream, SageVideoStream, VideoEntry, VideoPlayer, VideoSource};
pub use stream::{DecodedAudio, PixelFormat, VideoBuffer, VideoFrame, VideoStream};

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
