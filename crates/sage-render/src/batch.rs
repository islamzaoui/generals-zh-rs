//! CPU-side dynamic batches for water, shadows, roads, bridges, and 2D sprites.

use glam::Mat4;

use crate::{GpuMesh, RenderError, RenderVertex, WgpuRenderer};

mod ribbon;
mod roads;

pub use roads::{BridgeMesh, RoadMesh};

use ribbon::upload;

/// A dynamic grid mesh for animated water.
#[derive(Debug, Clone, PartialEq)]
pub struct WaterMesh {
    /// Water grid vertices, modified by wave updates.
    pub vertices: Vec<RenderVertex>,
    /// Water triangle indices.
    pub indices: Vec<u32>,
    base_heights: Vec<f32>,
    columns: u32,
    rows: u32,
    width: f32,
    depth: f32,
}
impl WaterMesh {
    /// Creates a flat water grid in the XZ plane.
    ///
    /// # Errors
    /// Returns an error for degenerate grid dimensions or invalid size.
    pub fn grid(
        width: f32,
        depth: f32,
        columns: u32,
        rows: u32,
        level: f32,
        color: [f32; 4],
    ) -> Result<Self, RenderError> {
        if columns < 2
            || rows < 2
            || !width.is_finite()
            || !depth.is_finite()
            || width <= 0.0
            || depth <= 0.0
            || !level.is_finite()
        {
            return Err(RenderError::InvalidBatch(
                "water grid dimensions and level must be valid".into(),
            ));
        }
        let mut vertices = Vec::with_capacity((columns * rows) as usize);
        let mut base_heights = Vec::with_capacity((columns * rows) as usize);
        for z in 0..rows {
            for x in 0..columns {
                // Grid coordinates are pixel-scale sample indices; f32 represents
                // every integer up to 2^24 exactly, far beyond any water grid.
                #[allow(clippy::cast_precision_loss)]
                let px = x as f32 / (columns - 1) as f32 * width;
                #[allow(clippy::cast_precision_loss)]
                let pz = z as f32 / (rows - 1) as f32 * depth;
                let mut vertex = RenderVertex::new([px, level, pz], [0.0, 1.0, 0.0], [px, pz]);
                vertex.color = color;
                vertices.push(vertex);
                base_heights.push(level);
            }
        }
        let mut indices = Vec::with_capacity(((columns - 1) * (rows - 1) * 6) as usize);
        for z in 0..rows - 1 {
            for x in 0..columns - 1 {
                let a = z * columns + x;
                let b = a + 1;
                let c = a + columns;
                let d = c + 1;
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        Ok(Self {
            vertices,
            indices,
            base_heights,
            columns,
            rows,
            width,
            depth,
        })
    }

    /// Updates wave displacement and normals in-place for the supplied time.
    ///
    /// The function is deterministic for a fixed time and does not use wall-clock state.
    pub fn update_waves(&mut self, time: f32, amplitude: f32, wavelength: f32) {
        if !time.is_finite()
            || !amplitude.is_finite()
            || !wavelength.is_finite()
            || wavelength <= 0.0
        {
            return;
        }
        let k = std::f32::consts::TAU / wavelength;
        for z in 0..self.rows {
            for x in 0..self.columns {
                let index = (z * self.columns + x) as usize;
                let px = self.vertices[index].position[0];
                let pz = self.vertices[index].position[2];
                let phase_x = k * px + time;
                let phase_z = k * pz - time * 0.73;
                let sx = phase_x.sin();
                let cz = phase_z.cos();
                self.vertices[index].position[1] = self.base_heights[index] + amplitude * sx * cz;
                let normal = glam::Vec3::new(
                    -amplitude * k * phase_x.cos() * cz,
                    1.0,
                    amplitude * k * sx * phase_z.sin(),
                )
                .normalize();
                self.vertices[index].normal = normal.to_array();
            }
        }
    }

    /// Returns the authored water surface dimensions.
    #[must_use]
    pub const fn dimensions(&self) -> (f32, f32) {
        (self.width, self.depth)
    }

    /// Uploads the current wave state.
    ///
    /// # Errors
    /// Returns an error when GPU buffer creation fails validation.
    pub fn upload(&self, renderer: &WgpuRenderer, transform: Mat4) -> Result<GpuMesh, RenderError> {
        upload(renderer, &self.vertices, &self.indices, transform)
    }
}

/// A projected planar shadow generated from caster triangles and a directional light.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowMesh {
    /// Shadow vertices.
    pub vertices: Vec<RenderVertex>,
    /// Shadow triangle indices.
    pub indices: Vec<u32>,
}
impl ShadowMesh {
    /// Projects caster vertices onto a horizontal receiver plane.
    ///
    /// The light direction points from each caster vertex toward the receiver.
    ///
    /// # Errors
    /// Returns an error for invalid indices, non-finite input, or a horizontal light direction.
    pub fn project_to_plane(
        caster_vertices: &[[f32; 3]],
        indices: &[u32],
        light_direction: [f32; 3],
        plane_height: f32,
        alpha: f32,
    ) -> Result<Self, RenderError> {
        if caster_vertices.is_empty()
            || indices.is_empty()
            || indices
                .iter()
                .any(|index| *index as usize >= caster_vertices.len())
            || caster_vertices
                .iter()
                .flatten()
                .any(|value| !value.is_finite())
            || light_direction.iter().any(|value| !value.is_finite())
            || !plane_height.is_finite()
            || !alpha.is_finite()
        {
            return Err(RenderError::InvalidBatch("shadow input is invalid".into()));
        }
        if light_direction[1].abs() < 0.0001 {
            return Err(RenderError::InvalidBatch(
                "shadow light direction is parallel to receiver".into(),
            ));
        }
        let mut vertices = Vec::with_capacity(caster_vertices.len());
        for point in caster_vertices {
            let t = (plane_height - point[1]) / light_direction[1];
            if t < 0.0 {
                return Err(RenderError::InvalidBatch(
                    "light rays do not intersect receiver in forward direction".into(),
                ));
            }
            let projected = [
                point[0] + light_direction[0] * t,
                plane_height + 0.001,
                point[2] + light_direction[2] * t,
            ];
            let mut vertex = RenderVertex::new(projected, [0.0, 1.0, 0.0], [point[0], point[2]]);
            vertex.color = [0.0, 0.0, 0.0, alpha.clamp(0.0, 1.0)];
            vertices.push(vertex);
        }
        Ok(Self {
            vertices,
            indices: indices.to_vec(),
        })
    }

    /// Uploads the projected shadow geometry.
    ///
    /// # Errors
    /// Returns an error when GPU buffer creation fails validation.
    pub fn upload(&self, renderer: &WgpuRenderer, transform: Mat4) -> Result<GpuMesh, RenderError> {
        upload(renderer, &self.vertices, &self.indices, transform)
    }
}

mod sprite;

pub use sprite::{SpriteBatch, SpriteQuad};

#[cfg(test)]
mod tests;
