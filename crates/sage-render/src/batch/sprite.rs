//! 2D orthographic sprite batching for UI and HUD rendering.

use glam::Mat4;

use crate::{GpuMesh, RenderError, RenderVertex, WgpuRenderer};

use super::ribbon::upload;

/// One 2D orthographic sprite quad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteQuad {
    /// Top-left screen position in pixels.
    pub position: [f32; 2],
    /// Quad width and height in pixels.
    pub size: [f32; 2],
    /// Top-left UV coordinate.
    pub uv_min: [f32; 2],
    /// Bottom-right UV coordinate.
    pub uv_max: [f32; 2],
    /// RGBA tint.
    pub color: [f32; 4],
}

/// Accumulates quads into one vertex/index batch for UI and HUD rendering.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SpriteBatch {
    /// Accumulated sprite vertices.
    pub vertices: Vec<RenderVertex>,
    /// Accumulated sprite triangle indices.
    pub indices: Vec<u32>,
}
impl SpriteBatch {
    /// Appends one quad to the batch.
    ///
    /// # Errors
    /// Returns an error for non-finite coordinates or non-positive dimensions.
    pub fn push(&mut self, quad: SpriteQuad) -> Result<(), RenderError> {
        if quad
            .position
            .iter()
            .chain(quad.size.iter())
            .chain(quad.uv_min.iter())
            .chain(quad.uv_max.iter())
            .chain(quad.color.iter())
            .any(|value| !value.is_finite())
            || quad.size[0] <= 0.0
            || quad.size[1] <= 0.0
        {
            return Err(RenderError::InvalidBatch(
                "sprite rectangle or tint is invalid".into(),
            ));
        }
        let x = quad.position[0];
        let y = quad.position[1];
        let w = quad.size[0];
        let h = quad.size[1];
        // Sprite batches are u32-indexed; overflowing the index space would
        // require more vertices than any GPU buffer can hold.
        #[allow(clippy::cast_possible_truncation)]
        let base = self.vertices.len() as u32;
        for (position, uv) in [
            ([x, y, 0.0], [quad.uv_min[0], quad.uv_min[1]]),
            ([x + w, y, 0.0], [quad.uv_max[0], quad.uv_min[1]]),
            ([x, y + h, 0.0], [quad.uv_min[0], quad.uv_max[1]]),
            ([x + w, y + h, 0.0], [quad.uv_max[0], quad.uv_max[1]]),
        ] {
            let mut vertex = RenderVertex::new(position, [0.35, 0.8, 0.45], uv);
            vertex.color = quad.color;
            self.vertices.push(vertex);
        }
        self.indices
            .extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
        Ok(())
    }

    /// Returns the number of quads in the batch.
    #[must_use]
    pub fn quad_count(&self) -> usize {
        self.indices.len() / 6
    }

    /// Uploads the batch using a pixel-space orthographic projection.
    ///
    /// # Errors
    /// Returns an error for invalid viewport sizes or empty batches.
    pub fn upload(
        &self,
        renderer: &WgpuRenderer,
        viewport_width: f32,
        viewport_height: f32,
    ) -> Result<GpuMesh, RenderError> {
        if !viewport_width.is_finite()
            || !viewport_height.is_finite()
            || viewport_width <= 0.0
            || viewport_height <= 0.0
        {
            return Err(RenderError::InvalidBatch(
                "sprite viewport dimensions must be positive".into(),
            ));
        }
        let projection =
            Mat4::orthographic_rh(0.0, viewport_width, viewport_height, 0.0, -1.0, 1.0);
        upload(renderer, &self.vertices, &self.indices, projection)
    }
}
