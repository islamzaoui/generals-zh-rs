//! Heightmap generation and four-layer terrain splatting data.

use glam::Mat4;

use crate::{GpuMesh, RenderError, RenderVertex, WgpuRenderer};

/// CPU mesh generated from a game heightmap.
#[derive(Debug, Clone, PartialEq)]
pub struct TerrainMesh {
    /// Terrain vertices with normalized four-layer splat weights.
    pub vertices: Vec<RenderVertex>,
    /// Triangle-list index buffer.
    pub indices: Vec<u32>,
    /// Number of height samples along the X axis.
    pub width: u32,
    /// Number of height samples along the Z axis.
    pub depth: u32,
}

impl TerrainMesh {
    /// Builds terrain vertices, smooth normals, UVs, and four-layer splat weights.
    ///
    /// Heights are unsigned 16-bit samples scaled into world units. An empty
    /// weight array assigns the first layer to every vertex; otherwise each
    /// sample must have four finite, non-negative weights.
    ///
    /// # Errors
    /// Returns an error for mismatched input arrays, degenerate dimensions,
    /// invalid scales, or invalid splat weights.
    pub fn from_heightmap(
        heights: &[u16],
        width: u32,
        depth: u32,
        horizontal_scale: f32,
        vertical_scale: f32,
        splat_weights: &[[f32; 4]],
    ) -> Result<Self, RenderError> {
        if width < 2 || depth < 2 {
            return Err(RenderError::InvalidTerrain(
                "heightmap must be at least 2x2".into(),
            ));
        }
        let count = (width as usize)
            .checked_mul(depth as usize)
            .ok_or_else(|| RenderError::InvalidTerrain("heightmap dimensions overflow".into()))?;
        if heights.len() != count {
            return Err(RenderError::InvalidTerrain(format!(
                "heightmap has {} samples, expected {count}",
                heights.len()
            )));
        }
        if !horizontal_scale.is_finite()
            || horizontal_scale <= 0.0
            || !vertical_scale.is_finite()
            || vertical_scale <= 0.0
        {
            return Err(RenderError::InvalidTerrain(
                "height scales must be finite and positive".into(),
            ));
        }
        if !splat_weights.is_empty() && splat_weights.len() != count {
            return Err(RenderError::InvalidTerrain(
                "splat weight count does not match heightmap".into(),
            ));
        }
        let w = width as usize;
        let d = depth as usize;
        let height_at = |x: usize, z: usize| f32::from(heights[z * w + x]) * vertical_scale;
        let mut vertices = Vec::with_capacity(count);
        for z in 0..d {
            for x in 0..w {
                let left = height_at(x.saturating_sub(1), z);
                let right = height_at((x + 1).min(w - 1), z);
                let north = height_at(x, z.saturating_sub(1));
                let south = height_at(x, (z + 1).min(d - 1));
                let dx = (right - left)
                    / (if x == 0 || x + 1 == w {
                        horizontal_scale
                    } else {
                        2.0 * horizontal_scale
                    });
                let dz = (south - north)
                    / (if z == 0 || z + 1 == d {
                        horizontal_scale
                    } else {
                        2.0 * horizontal_scale
                    });
                let normal = glam::Vec3::new(-dx, 1.0, -dz).normalize().to_array();
                let weights = if splat_weights.is_empty() {
                    [1.0, 0.0, 0.0, 0.0]
                } else {
                    let raw = splat_weights[z * w + x];
                    if raw.iter().any(|value| !value.is_finite() || *value < 0.0) {
                        return Err(RenderError::InvalidTerrain(
                            "splat weights must be finite and non-negative".into(),
                        ));
                    }
                    let total = raw.iter().sum::<f32>();
                    if total <= f32::EPSILON {
                        [1.0, 0.0, 0.0, 0.0]
                    } else {
                        raw.map(|value| value / total)
                    }
                };
                vertices.push(RenderVertex {
                    position: [
                        x as f32 * horizontal_scale,
                        height_at(x, z),
                        z as f32 * horizontal_scale,
                    ],
                    normal,
                    uv: [x as f32, z as f32],
                    uv1: [x as f32, z as f32],
                    uv2: [x as f32, z as f32],
                    uv3: [x as f32, z as f32],
                    color: [1.0; 4],
                    ambient: [1.0; 3],
                    emissive: [0.0; 3],
                    specular: [0.0; 3],
                    splat_weights: weights,
                    bone_index: 0,
                    mapper_codes: [0; 4],
                    mapper_params0: [1.0, 1.0, 0.0, 0.0],
                    mapper_params1: [1.0, 1.0, 0.0, 0.0],
                    mapper_extra_params0: [1.0, 1.0, 0.0, 0.0],
                    mapper_extra_params1: [1.0, 1.0, 0.0, 0.0],
                    material_flags: 0,
                });
            }
        }
        let mut indices = Vec::with_capacity((w - 1) * (d - 1) * 6);
        for z in 0..(d - 1) {
            for x in 0..(w - 1) {
                let a = (z * w + x) as u32;
                let b = a + 1;
                let c = a + width;
                let e = c + 1;
                indices.extend_from_slice(&[a, c, b, b, c, e]);
            }
        }
        Ok(Self {
            vertices,
            indices,
            width,
            depth,
        })
    }

    /// Uploads the generated terrain buffers to the selected renderer.
    ///
    /// # Errors
    /// Returns an error when the GPU rejects the generated buffers.
    pub fn upload(&self, renderer: &WgpuRenderer, transform: Mat4) -> Result<GpuMesh, RenderError> {
        GpuMesh::from_vertices(
            renderer.device(),
            &self.vertices,
            &self.indices,
            transform,
            renderer.transform_layout(),
            renderer.bone_layout(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heightmap_generates_grid_indices_normals_and_splat_weights() {
        let heights = [0, 0, 0, 10, 10, 10, 20, 20, 20];
        let splat = [[0.0, 2.0, 2.0, 0.0]; 9];
        let mesh = TerrainMesh::from_heightmap(&heights, 3, 3, 2.0, 0.1, &splat).unwrap();
        assert_eq!(mesh.vertices.len(), 9);
        assert_eq!(mesh.indices.len(), 24);
        assert!((mesh.vertices[0].splat_weights[1] - 0.5).abs() < 0.0001);
        assert!((mesh.vertices[0].normal[1] - 0.8944272).abs() < 0.001);
        assert!((mesh.vertices[0].normal[2] + 0.4472136).abs() < 0.001);
    }

    #[test]
    fn rejects_bad_splat_arrays_and_scales() {
        assert!(TerrainMesh::from_heightmap(&[0; 4], 2, 2, 1.0, 1.0, &[[1.0; 4]]).is_err());
        assert!(TerrainMesh::from_heightmap(&[0; 4], 2, 2, 0.0, 1.0, &[]).is_err());
    }
}
