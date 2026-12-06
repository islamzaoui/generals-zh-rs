//! Shell-side video decoding and retained frame presentation.

use std::time::Duration;

use game_client::GameClientRenderer;
use sage_video::{DecodedAudio, PixelFormat, VideoBuffer, VideoError, VideoFrame, VideoPlayer};
use tracing::warn;

use crate::{ui_assets::UiImageAssets, ui_render::VIDEO_FRAME_TEXTURE_KEY};

/// One decoded frame with its movie name and the audio decoded alongside it.
type DecodedFrame = (String, VideoFrame, Vec<DecodedAudio>);

/// Owns the open movie and the last decoded frame shown by the shell.
pub(crate) struct VideoPresentation {
    player: VideoPlayer,
    frame: Option<VideoFrame>,
}

impl VideoPresentation {
    /// Wraps the launcher's initialized video player.
    #[must_use]
    pub(crate) fn new(player: VideoPlayer) -> Self {
        Self {
            player,
            frame: None,
        }
    }

    /// Borrows the player for lifecycle and diagnostic operations.
    #[must_use]
    pub(crate) fn player(&self) -> &VideoPlayer {
        &self.player
    }

    /// Mutably borrows the player for focus and shutdown operations.
    pub(crate) fn player_mut(&mut self) -> &mut VideoPlayer {
        &mut self.player
    }

    /// Returns the frame currently presented in the full-screen movie pass.
    #[must_use]
    pub(crate) fn frame(&self) -> Option<&VideoFrame> {
        self.frame.as_ref()
    }

    /// Advances playback and uploads each decoded frame into a reusable texture.
    ///
    /// Movie audio is dropped on this path; callers that mediate audio (the launcher's
    /// `kira` manager) use [`Self::tick_with_audio`] instead.
    #[allow(dead_code)]
    pub(crate) fn tick(
        &mut self,
        elapsed: Duration,
        renderer: Option<&GameClientRenderer>,
        assets: &mut UiImageAssets,
    ) {
        self.tick_with_audio(elapsed, renderer, assets, &mut |_| {});
    }

    /// Advances playback like [`Self::tick`], handing each decoded audio chunk to `sink`
    /// in the same tick its frame is presented. The shell's audio manager owns playback
    /// (sample rate, channels, and the already-applied upstream volume gain); this seam
    /// keeps `sage-video` free of any audio-crate dependency.
    pub(crate) fn tick_with_audio(
        &mut self,
        elapsed: Duration,
        renderer: Option<&GameClientRenderer>,
        assets: &mut UiImageAssets,
        sink: &mut dyn FnMut(&DecodedAudio),
    ) {
        // A final frame remains visible for one redraw before this next-tick cleanup.
        if self.player.stream_count() > 0 && !self.player.is_playing() {
            self.player.close_all_streams();
            self.frame = None;
            assets.remove_dynamic_texture(VIDEO_FRAME_TEXTURE_KEY);
        }
        self.player.update(elapsed);

        match self.decode_ready_frame() {
            Ok(Some((name, frame, audio))) => {
                if let Some(renderer) = renderer {
                    if let Err(failure) = assets.upload_dynamic_rgba8(
                        renderer,
                        VIDEO_FRAME_TEXTURE_KEY,
                        frame.width,
                        frame.height,
                        &frame.pixels,
                    ) {
                        warn!(%failure, movie = %name, "Could not upload the decoded movie frame");
                    }
                }
                for chunk in &audio {
                    sink(chunk);
                }
                self.frame = Some(frame);
            }
            Ok(None) => {}
            Err((name, failure)) => {
                warn!(%failure, movie = %name, "Movie cannot be decoded; closing the stream");
                self.player.close_all_streams();
                self.frame = None;
                assets.remove_dynamic_texture(VIDEO_FRAME_TEXTURE_KEY);
            }
        }
    }

    /// Recreates the dynamic texture after a renderer/device restart.
    pub(crate) fn restore_texture(
        &self,
        renderer: &GameClientRenderer,
        assets: &mut UiImageAssets,
    ) {
        let Some(frame) = self.frame.as_ref() else {
            return;
        };
        if let Err(failure) = assets.upload_dynamic_rgba8(
            renderer,
            VIDEO_FRAME_TEXTURE_KEY,
            frame.width,
            frame.height,
            &frame.pixels,
        ) {
            warn!(%failure, "Could not restore the movie texture after renderer initialization");
        }
    }

    fn decode_ready_frame(
        &mut self,
    ) -> Result<Option<DecodedFrame>, (String, VideoError)> {
        let Some(stream) = self.player.first_stream() else {
            return Ok(None);
        };
        if !stream.is_frame_ready() {
            return Ok(None);
        }
        let name = stream.name().to_owned();
        let decoded = stream.frame_decompress().and_then(|()| {
            let width = stream.width();
            let height = stream.height();
            let mut buffer = VideoBuffer::new(PixelFormat::X8R8G8B8, width, height)?;
            stream.frame_render(&mut buffer)?;
            VideoFrame::new(width, height, buffer.bytes().to_vec())
        });
        match decoded {
            Ok(frame) => {
                // Audio decoded with this frame travels to the sink in the same tick.
                let audio = stream.take_audio();
                stream.frame_next();
                Ok(Some((name, frame, audio)))
            }
            Err(failure) => Err((name, failure)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sage_video::{VideoEntry, VideoSource};

    /// The synthetic poster fixture shared with the `sage-video` tests (hand-built, no EA
    /// footage; see `crates/sage-video/tests/fixtures/generate-synthetic.ps1`).
    const SYNTHETIC_BIK: &[u8] = include_bytes!("../../sage-video/tests/fixtures/synthetic.bik");

    struct FixtureSource;

    impl VideoSource for FixtureSource {
        fn read(&self, _virtual_path: &str) -> Option<Vec<u8>> {
            Some(SYNTHETIC_BIK.to_vec())
        }
    }

    #[test]
    fn decoded_frame_and_audio_reach_the_presentation_seam() {
        let mut player = VideoPlayer::new();
        player.add_video(VideoEntry::new("Synthetic", "synthetic.bik", ""));
        player.open(&FixtureSource, "Synthetic").unwrap();
        let mut presentation = VideoPresentation::new(player);
        let mut assets = UiImageAssets::default();

        let mut heard: Vec<(u32, u16, usize)> = Vec::new();
        presentation.tick_with_audio(
            Duration::ZERO,
            None,
            &mut assets,
            &mut |chunk: &DecodedAudio| {
                heard.push((chunk.sample_rate, chunk.channels, chunk.samples.len()));
                assert!(chunk.samples.iter().all(|sample| *sample == 0));
            },
        );

        assert_eq!(heard, vec![(22050, 1, 2880)], "one silent chunk for frame 0");
        let frame = presentation.frame().expect("frame is presented");
        assert_eq!((frame.width, frame.height), (16, 16));
        assert_eq!(&frame.pixels[0..4], &[255, 183, 132, 255]);
    }
}
