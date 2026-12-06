//! The Bink stream adapter.
//!
//! Ported from: `Core/GameEngineDevice/Source/VideoDevice/Bink/BinkVideoPlayer.cpp`
//! (`BinkVideoStream::frameDecompress`/`frameRender`/`frameNext`/`frameGoto`) and
//! `Core/GameEngineDevice/Source/VideoDevice/FFmpeg/FFmpegVideoPlayer.cpp`
//! (`FFmpegVideoStream::frameRender`, whose `sws_scale` into the `VideoBuffer` formats this
//! adapter reproduces by decoding to RGBA and blitting).
//!
//! The licensed `binkw32` decoder and the native `FFmpeg` libraries are both avoided: frames
//! decode through the pure-Rust `infinitier_bik_decoder` crate (see the spike notes in
//! `crate::lib`), driven from an in-memory `Cursor` over the VFS bytes. The decoder is
//! sequential, so seeks rewind it and skip forward; ordinary playback only ever pulls the next
//! frame.

use std::io::Cursor;
use std::time::Duration;

use infinitier_bik_decoder::{
    BikOutputFormat, BikPixels, BikStreamingDecoder,
};

use crate::VideoError;
use crate::container::BinkHeader;
use crate::stream::{DecodedAudio, VideoBuffer, VideoFrame, VideoStream};

/// A Bink movie stream backed by the pure-Rust decoder.
pub struct BinkVideoStream {
    name: String,
    bytes: Vec<u8>,
    header: BinkHeader,
    decoder: BikStreamingDecoder<Cursor<Vec<u8>>>,
    /// Index of the next frame the decoder will pull.
    decoder_index: usize,
    frame_index: i32,
    elapsed: Duration,
    frame_period: Duration,
    ready: bool,
    decoded: Option<VideoFrame>,
    /// Audio decoded with the current frame, waiting for [`Self::take_audio`].
    pending_audio: Vec<DecodedAudio>,
    /// Linear gain applied to handed-out samples (upstream `BinkSetVolume` scaling).
    audio_gain: f32,
    /// Whether audio output is suspended (no valid audio provider right now).
    audio_suspended: bool,
    /// Set when the stream was closed or the audio provider went away.
    closed: bool,
}

fn make_decoder(
    bytes: &[u8],
    name: &str,
) -> Result<BikStreamingDecoder<Cursor<Vec<u8>>>, VideoError> {
    BikStreamingDecoder::new(Cursor::new(bytes.to_vec()), name)
        .map(|decoder| decoder.with_output_format(BikOutputFormat::Rgba))
        .map_err(|failure| {
            VideoError::UnsupportedCodec(format!("Bink decoder rejected '{name}': {failure}"))
        })
}

impl BinkVideoStream {
    /// Opens a Bink movie from its full file bytes.
    ///
    /// # Errors
    ///
    /// Returns [`VideoError::Decode`] when the header does not parse, or
    /// [`VideoError::UnsupportedCodec`] when the decoder cannot handle the movie (a Bink
    /// variant outside the Bink 1 family, for example).
    pub fn from_bytes(name: impl Into<String>, bytes: Vec<u8>) -> Result<Self, VideoError> {
        let name = name.into();
        let header = BinkHeader::parse(&bytes)?;
        let decoder = make_decoder(&bytes, &name)?;
        let frames_per_second = header.frames_per_second();
        let frame_period = if frames_per_second > 0.0 {
            Duration::from_secs_f32(1.0 / frames_per_second)
        } else {
            Duration::from_millis(33)
        };
        Ok(Self {
            name,
            bytes,
            header,
            decoder,
            decoder_index: 0,
            frame_index: 0,
            elapsed: Duration::ZERO,
            frame_period,
            ready: true,
            decoded: None,
            pending_audio: Vec::new(),
            audio_gain: 1.0,
            audio_suspended: false,
            closed: false,
        })
    }

    /// The parsed Bink header (dimensions, frame count, audio tracks).
    #[must_use]
    pub fn header(&self) -> &BinkHeader {
        &self.header
    }

    /// Rebuilds the sequential decoder from the retained bytes (a backward seek).
    fn recreate_decoder(&mut self) -> Result<(), VideoError> {
        self.decoder = make_decoder(&self.bytes, &self.name)?;
        self.decoder_index = 0;
        Ok(())
    }

    /// Pulls and discards frames until the decoder sits on `target`.
    fn skip_to(&mut self, target: usize) -> Result<(), VideoError> {
        if self.decoder_index > target {
            self.recreate_decoder()?;
        }
        while self.decoder_index < target {
            match self.decoder.next_frame() {
                Ok(Some(_)) => self.decoder_index += 1,
                Ok(None) => {
                    return Err(VideoError::SeekOutOfRange {
                        index: i32::try_from(target).unwrap_or(i32::MAX),
                        count: self.frame_count(),
                    });
                }
                Err(failure) => {
                    return Err(VideoError::Decode(format!(
                        "Bink decode failed while seeking: {failure}"
                    )));
                }
            }
        }
        Ok(())
    }
}

impl VideoStream for BinkVideoStream {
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
            return Err(VideoError::Decode("Bink stream is closed".to_owned()));
        }
        if self.decoded.is_some() {
            return Ok(());
        }
        let target = usize::try_from(self.frame_index).unwrap_or(0);
        self.skip_to(target)?;
        let frame = match self.decoder.next_frame() {
            Ok(Some(frame)) => frame,
            Ok(None) => {
                return Err(VideoError::SeekOutOfRange {
                    index: self.frame_index,
                    count: self.frame_count(),
                });
            }
            Err(failure) => {
                return Err(VideoError::Decode(format!(
                    "Bink decode failed at frame {}: {failure}",
                    self.frame_index
                )));
            }
        };
        self.decoder_index += 1;
        let pixels = match frame.video.pixels {
            BikPixels::Rgba(pixels) => pixels,
            BikPixels::Yuv(_) => {
                return Err(VideoError::Decode(
                    "Bink decoder returned YUV planes instead of RGBA".to_owned(),
                ));
            }
        };
        self.pending_audio = frame
            .audio
            .into_iter()
            .map(|chunk| DecodedAudio {
                sample_rate: chunk.sample_rate,
                channels: u16::from(chunk.channels),
                samples: chunk.samples,
            })
            .collect();
        self.decoded = Some(VideoFrame::new(
            self.header.width,
            self.header.height,
            pixels,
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
        self.decoded = None;
        self.pending_audio.clear();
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
        self.closed || (self.frame_index + 1 >= self.frame_count() && !self.ready)
    }

    fn take_audio(&mut self) -> Vec<DecodedAudio> {
        if self.closed || self.audio_suspended {
            self.pending_audio.clear();
            return Vec::new();
        }
        let gain = self.audio_gain;
        let mut chunks = std::mem::take(&mut self.pending_audio);
        if (gain - 1.0).abs() > f32::EPSILON {
            for chunk in &mut chunks {
                for sample in &mut chunk.samples {
                    let scaled = f32::from(*sample) * gain;
                    #[allow(clippy::cast_possible_truncation)]
                    let value = scaled
                        .round()
                        .clamp(f32::from(i16::MIN), f32::from(i16::MAX)) as i16;
                    *sample = value;
                }
            }
        }
        chunks
    }

    fn set_audio_volume(&mut self, volume: f32) {
        self.audio_gain = upstream_audio_gain(volume);
    }

    fn audio_volume(&self) -> f32 {
        self.audio_gain
    }

    fn set_audio_suspended(&mut self, suspended: bool) {
        self.audio_suspended = suspended;
        if suspended {
            self.pending_audio.clear();
        }
    }

    fn close(&mut self) {
        self.closed = true;
        self.decoded = None;
        self.pending_audio.clear();
    }

    fn is_closed(&self) -> bool {
        self.closed
    }
}

/// The upstream movie-audio gain for a speech volume in `0.0..=1.0`.
///
/// Ported from `BinkVideoPlayer::calculateMovieAudioVolume` in
/// `Core/GameEngineDevice/Source/VideoDevice/Bink/BinkVideoPlayer.cpp`:
/// `mod = (Int)((volume * 0.8f) * 100) + 1`, then the Bink volume is `(32768 * mod) / 100`
/// (never zero, which Bink would read as full volume). The linear gain handed to the seed's
/// audio mediation is that Bink volume over full scale, i.e. `mod / 100`.
#[must_use]
pub fn upstream_audio_gain(volume: f32) -> f32 {
    #[allow(clippy::cast_possible_truncation)]
    let modifier = ((volume.clamp(0.0, 1.0) * 0.8) * 100.0) as i32 + 1;
    #[allow(clippy::cast_precision_loss)]
    let gain = modifier as f32 / 100.0;
    gain
}
