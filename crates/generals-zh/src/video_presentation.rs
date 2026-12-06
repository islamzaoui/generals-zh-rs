//! Shell-side video decoding and retained frame presentation.

use std::time::Duration;

use game_client::GameClientRenderer;
use sage_video::{PixelFormat, VideoBuffer, VideoError, VideoFrame, VideoPlayer};
use tracing::warn;

use crate::{
    ui_assets::UiImageAssets,
    ui_render::VIDEO_FRAME_TEXTURE_KEY,
};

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
    pub(crate) const fn player(&self) -> &VideoPlayer {
        &self.player
    }

    /// Mutably borrows the player for focus and shutdown operations.
    pub(crate) const fn player_mut(&mut self) -> &mut VideoPlayer {
        &mut self.player
    }

    /// Returns the frame currently presented in the full-screen movie pass.
    #[must_use]
    pub(crate) const fn frame(&self) -> Option<&VideoFrame> {
        self.frame.as_ref()
    }

    /// Advances playback and uploads each decoded frame into a reusable texture.
    pub(crate) fn tick(
        &mut self,
        elapsed: Duration,
        renderer: Option<&GameClientRenderer>,
        assets: &mut UiImageAssets,
    ) {
        // A final frame remains visible for one redraw before this next-tick cleanup.
        if self.player.stream_count() > 0 && !self.player.is_playing() {
            self.player.close_all_streams();
            self.frame = None;
            assets.remove_dynamic_texture(VIDEO_FRAME_TEXTURE_KEY);
        }
        self.player.update(elapsed);

        match self.decode_ready_frame() {
            Ok(Some((name, frame))) => {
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
    ) -> Result<Option<(String, VideoFrame)>, (String, VideoError)> {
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
                stream.frame_next();
                Ok(Some((name, frame)))
            }
            Err(failure) => Err((name, failure)),
        }
    }
}
