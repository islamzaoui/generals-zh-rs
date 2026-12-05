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
    /// Appends a standard axis-aligned UV quad to the batch.
    ///
    /// # Errors
    /// Returns an error for non-finite coordinates or non-positive dimensions.
    pub fn push(&mut self, quad: SpriteQuad) -> Result<(), RenderError> {
        let uv = quad.uv_min;
        let max = quad.uv_max;
        self.push_with_uvs(
            quad,
            [
                uv,
                [max[0], uv[1]],
                [uv[0], max[1]],
                max,
            ],
        )
    }

    /// Appends a quad with independent UVs for each displayed corner.
    ///
    /// Corner order is top-left, top-right, bottom-left, bottom-right. This
    /// supports atlas entries packed with a 90-degree rotation without
    /// changing the authored source rectangle.
    ///
    /// # Errors
    /// Returns an error for non-finite coordinates, UVs, or tint values,
    /// non-positive dimensions, or an exhausted u32 index space.
    pub fn push_with_uvs(
        &mut self,
        quad: SpriteQuad,
        uv_corners: [[f32; 2]; 4],
    ) -> Result<(), RenderError> {
        if quad
            .position
            .iter()
            .chain(quad.size.iter())
            .chain(quad.uv_min.iter())
            .chain(quad.uv_max.iter())
            .chain(quad.color.iter())
            .chain(uv_corners.iter().flatten())
            .any(|value| !value.is_finite())
            || quad.size[0] <= 0.0
            || quad.size[1] <= 0.0
        {
            return Err(RenderError::InvalidBatch(
                "sprite rectangle, UV coordinates, or tint is invalid".into(),
            ));
        }

        let base = u32::try_from(self.vertices.len()).map_err(|_| {
            RenderError::InvalidBatch("sprite batch exceeds the u32 index space".into())
        })?;
        base.checked_add(3).ok_or_else(|| {
            RenderError::InvalidBatch("sprite batch exceeds the u32 index space".into())
        })?;

        let x = quad.position[0];
        let y = quad.position[1];
        let w = quad.size[0];
        let h = quad.size[1];
        let positions = [[x, y, 0.0], [x + w, y, 0.0], [x, y + h, 0.0], [x + w, y + h, 0.0]];
        for (position, uv) in positions.into_iter().zip(uv_corners) {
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
