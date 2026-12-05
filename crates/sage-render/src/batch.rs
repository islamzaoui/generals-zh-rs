//! CPU-side dynamic batches for water, shadows, roads, bridges, and 2D sprites.

use glam::Mat4;

use crate::{GpuMesh, RenderError, RenderVertex, WgpuRenderer};

fn upload(
    renderer: &WgpuRenderer,
    vertices: &[RenderVertex],
    indices: &[u32],
    transform: Mat4,
) -> Result<GpuMesh, RenderError> {
    GpuMesh::from_vertices(
        renderer.device(),
        vertices,
        indices,
        transform,
        renderer.transform_layout(),
        renderer.bone_layout(),
    )
}

fn ribbon(
    points: &[[f32; 3]],
    half_width: f32,
    color: [f32; 4],
) -> Result<(Vec<RenderVertex>, Vec<u32>), RenderError> {
    if points.len() < 2 || !half_width.is_finite() || half_width <= 0.0 {
        return Err(RenderError::InvalidBatch(
            "ribbon needs two points and a positive finite width".into(),
        ));
    }
    if points.iter().flatten().any(|value| !value.is_finite()) {
        return Err(RenderError::InvalidBatch(
            "ribbon points must be finite".into(),
        ));
    }
    let mut vertices = Vec::with_capacity(points.len() * 2);
    let mut indices = Vec::with_capacity((points.len() - 1) * 6);
    let mut distance = 0.0_f32;
    for index in 0..points.len() {
        let previous = points[index.saturating_sub(1)];
        let next = points[(index + 1).min(points.len() - 1)];
        let dx = next[0] - previous[0];
        let dz = next[2] - previous[2];
        let length = dx.hypot(dz);
        if length <= f32::EPSILON {
            return Err(RenderError::InvalidBatch(
                "ribbon contains a zero-length segment".into(),
            ));
        }
        let side = [-dz / length * half_width, 0.0, dx / length * half_width];
        if index > 0 {
            let before = points[index - 1];
            let current = points[index];
            distance += (current[0] - before[0]).hypot(current[2] - before[2]);
        }
        for sign in [1.0, -1.0] {
            let mut vertex = RenderVertex::new(
                [
                    points[index][0] + side[0] * sign,
                    points[index][1],
                    points[index][2] + side[2] * sign,
                ],
                [0.0, 1.0, 0.0],
                [if sign > 0.0 { 0.0 } else { 1.0 }, distance],
            );
            vertex.color = color;
            vertices.push(vertex);
        }
        if index > 0 {
            let base = (index * 2) as u32;
            let a = base - 2;
            let b = base - 1;
            let c = base;
            let d = base + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    Ok((vertices, indices))
}

/// Generated road ribbon geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct RoadMesh {
    /// Road ribbon vertices.
    pub vertices: Vec<RenderVertex>,
    /// Road triangle indices.
    pub indices: Vec<u32>,
}
impl RoadMesh {
    /// Extrudes a horizontal polyline into a textured ribbon.
    ///
    /// # Errors
    /// Returns an error for fewer than two points, invalid width, or degenerate segments.
    pub fn from_polyline(
        points: &[[f32; 3]],
        half_width: f32,
        color: [f32; 4],
    ) -> Result<Self, RenderError> {
        let (vertices, indices) = ribbon(points, half_width, color)?;
        Ok(Self { vertices, indices })
    }

    /// Uploads the road vertex/index buffers.
    ///
    /// # Errors
    /// Returns an error if GPU buffer creation fails validation.
    pub fn upload(&self, renderer: &WgpuRenderer, transform: Mat4) -> Result<GpuMesh, RenderError> {
        upload(renderer, &self.vertices, &self.indices, transform)
    }
}

/// Generated bridge deck ribbon geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct BridgeMesh {
    /// Bridge deck vertices.
    pub vertices: Vec<RenderVertex>,
    /// Bridge deck triangle indices.
    pub indices: Vec<u32>,
}
impl BridgeMesh {
    /// Builds a raised bridge deck by extruding a route polyline.
    ///
    /// # Errors
    /// Returns an error for invalid route geometry, width, or deck height.
    pub fn from_polyline(
        points: &[[f32; 3]],
        half_width: f32,
        deck_offset: f32,
        color: [f32; 4],
    ) -> Result<Self, RenderError> {
        if !deck_offset.is_finite() {
            return Err(RenderError::InvalidBatch(
                "bridge deck offset must be finite".into(),
            ));
        }
        let raised: Vec<[f32; 3]> = points
            .iter()
            .map(|point| [point[0], point[1] + deck_offset, point[2]])
            .collect();
        let (vertices, indices) = ribbon(&raised, half_width, color)?;
        Ok(Self { vertices, indices })
    }

    /// Uploads the bridge deck buffers.
    ///
    /// # Errors
    /// Returns an error if GPU buffer creation fails validation.
    pub fn upload(&self, renderer: &WgpuRenderer, transform: Mat4) -> Result<GpuMesh, RenderError> {
        upload(renderer, &self.vertices, &self.indices, transform)
    }
}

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
                let px = x as f32 / (columns - 1) as f32 * width;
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
                let dydx = amplitude * k * phase_x.cos() * cz;
                let dydz = -amplitude * k * sx * phase_z.sin();
                self.vertices[index].normal =
                    glam::Vec3::new(-dydx, 1.0, -dydz).normalize().to_array();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn road_and_bridge_generate_distinct_deck_heights() {
        let route = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [8.0, 1.0, 0.0]];
        let road = RoadMesh::from_polyline(&route, 2.0, [1.0; 4]).unwrap();
        let bridge = BridgeMesh::from_polyline(&route, 2.0, 3.0, [1.0; 4]).unwrap();
        assert_eq!(road.indices.len(), 12);
        assert_eq!(bridge.vertices[0].position[1], 3.0);
    }

    #[test]
    fn water_wave_updates_height_and_normal_deterministically() {
        let mut water = WaterMesh::grid(8.0, 8.0, 3, 3, 2.0, [0.1, 0.2, 0.4, 0.7]).unwrap();
        water.update_waves(1.0, 0.5, 4.0);
        assert_ne!(water.vertices[4].position[1], 2.0);
        assert!((glam::Vec3::from_array(water.vertices[4].normal).length() - 1.0).abs() < 0.001);
    }

    #[test]
    fn shadow_projection_hits_receiver_plane() {
        let shadow = ShadowMesh::project_to_plane(
            &[[0.0, 4.0, 0.0], [1.0, 4.0, 0.0], [0.0, 4.0, 1.0]],
            &[0, 1, 2],
            [0.5, -1.0, 0.25],
            0.0,
            0.4,
        )
        .unwrap();
        assert!(
            shadow
                .vertices
                .iter()
                .all(|vertex| (vertex.position[1] - 0.001).abs() < 0.0001)
        );
    }

    #[test]
    fn sprite_batch_emits_six_indices_per_quad() {
        let mut batch = SpriteBatch::default();
        batch
            .push(SpriteQuad {
                position: [4.0, 8.0],
                size: [100.0, 24.0],
                uv_min: [0.0, 0.0],
                uv_max: [1.0, 1.0],
                color: [1.0; 4],
            })
            .unwrap();
        assert_eq!(batch.quad_count(), 1);
        assert_eq!(batch.vertices.len(), 4);
        assert_eq!(batch.indices.len(), 6);
    }
}
