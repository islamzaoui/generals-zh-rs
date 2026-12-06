//! Offscreen render-to-texture and GPU readback for headless renderers.

use std::sync::mpsc;

use winit::dpi::PhysicalSize;

use crate::{RenderError, renderer::RenderScene};

use super::WgpuRenderer;
use crate::pipeline::create_depth_target;

impl WgpuRenderer {
    /// Resizes the swapchain and depth target after a physical window resize.
    /// No-op surface handling for headless renderers without a surface.
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        if let (Some(surface), Some(config)) = (&self.surface, &mut self.config) {
            config.width = size.width;
            config.height = size.height;
            surface.configure(&self.device, config);
        }
        let (texture, view) = create_depth_target(&self.device, size.width, size.height);
        self.depth_texture = texture;
        self.depth_view = view;
    }

    /// Returns the window whose surface is presented, if this renderer was
    /// created with one (headless renderers return `None`).
    #[must_use]
    pub fn window(&self) -> Option<&std::sync::Arc<winit::window::Window>> {
        self.window.as_ref()
    }

    /// Returns (and clears) the first uncaptured GPU error reported since
    /// the last call, if any.
    pub fn take_uncaptured_error(&self) -> Option<String> {
        self.uncaptured_error
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
    }

    /// Returns an error if an uncaptured GPU error has been reported.
    pub(crate) fn check_gpu_errors(&self) -> Result<(), RenderError> {
        match self.take_uncaptured_error() {
            Some(error) => Err(RenderError::Uncaptured(error)),
            None => Ok(()),
        }
    }
}

impl WgpuRenderer {
    /// Creates a color render target usable with
    /// [`Self::render_scene_to_texture`] and [`Self::readback_rgba8`].
    ///
    /// The target must match this renderer's depth-target size.
    #[must_use]
    pub fn create_render_target(
        &self,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sage-render-offscreen-target"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    /// Renders a scene into an offscreen texture instead of presenting.
    ///
    /// Works on both surface and headless renderers. The target size must
    /// match the depth target created at construction (window size, or the
    /// size passed to [`Self::new_headless`]).
    ///
    /// # Errors
    /// Returns an error for invalid scene state, size mismatch, or an
    /// uncaptured GPU error reported while encoding.
    pub fn render_scene_to_texture(
        &mut self,
        clear: [f64; 4],
        scene: &RenderScene<'_>,
        target: &wgpu::Texture,
    ) -> Result<(), RenderError> {
        let target_size = target.size();
        let depth_size = self.depth_texture.size();
        if target_size.width != depth_size.width || target_size.height != depth_size.height {
            return Err(RenderError::InvalidBatch(format!(
                "offscreen target {}x{} does not match depth target {}x{}",
                target_size.width, target_size.height, depth_size.width, depth_size.height
            )));
        }
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        self.encode_scene(clear, scene, &view, target.format())?;
        let _ = self.device.poll(wgpu::Maintain::Wait);
        self.check_gpu_errors()
    }

    /// Copies an RGBA8 texture back to tightly packed CPU bytes.
    ///
    /// Rows are returned without the 256-byte readback padding.
    ///
    /// # Errors
    /// Returns an error for non-RGBA8 textures, mapping failures, or an
    /// uncaptured GPU error reported while copying.
    pub fn readback_rgba8(
        &self,
        target: &wgpu::Texture,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        if target.format() != wgpu::TextureFormat::Rgba8UnormSrgb {
            return Err(RenderError::InvalidBatch(
                "readback requires an Rgba8UnormSrgb texture".into(),
            ));
        }
        if width == 0 || height == 0 {
            return Err(RenderError::InvalidBatch(
                "readback size must be non-zero".into(),
            ));
        }
        let row_bytes = width
            .checked_mul(4)
            .ok_or_else(|| RenderError::InvalidBatch("readback row overflow".into()))?
            .next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let padded_len = (row_bytes as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| RenderError::InvalidBatch("readback size overflow".into()))?;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sage-render-readback-buffer"),
            size: padded_len as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("sage-render-readback-encoder"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = buffer.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        let _ = self.device.poll(wgpu::Maintain::Wait);
        receiver
            .recv()
            .map_err(|_| RenderError::Device("readback mapping channel closed".into()))?
            .map_err(|error| RenderError::Device(format!("readback mapping failed: {error:?}")))?;
        let mapped = slice.get_mapped_range();
        let tight_row = (width * 4) as usize;
        let mut out = Vec::with_capacity(tight_row * height as usize);
        for row in mapped.chunks_exact(row_bytes as usize) {
            out.extend_from_slice(&row[..tight_row]);
        }
        drop(mapped);
        buffer.unmap();
        self.check_gpu_errors()?;
        Ok(out)
    }
}
