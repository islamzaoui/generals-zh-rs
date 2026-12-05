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

/// Builds one terrain vertex from the heightmap sample grid.
///
/// `column` and `row` are sample indices, `width_samples` and `depth_samples`
/// are the grid dimensions, and `height_at` returns the vertical world height
/// of a sample. Keeping this separate from the grid traversal in
/// [`TerrainMesh::from_heightmap`] preserves the emitted vertex order and values.
///
/// Sample indices and grid dimensions are bounded by the caller-supplied
/// heightmap, which must fit in memory, so `usize` to `f32` conversions for
/// positions and texture coordinates are exact for any practical terrain size.
#[allow(clippy::cast_precision_loss)]
fn terrain_vertex(
    column: usize,
    row: usize,
    width_samples: usize,
    depth_samples: usize,
    horizontal_scale: f32,
    height_at: &impl Fn(usize, usize) -> f32,
    splat_weights: &[[f32; 4]],
) -> Result<RenderVertex, RenderError> {
    let left = height_at(column.saturating_sub(1), row);
    let right = height_at((column + 1).min(width_samples - 1), row);
    let north = height_at(column, row.saturating_sub(1));
    let south = height_at(column, (row + 1).min(depth_samples - 1));
    let dx = (right - left)
        / (if column == 0 || column + 1 == width_samples {
            horizontal_scale
        } else {
            2.0 * horizontal_scale
        });
    let dz = (south - north)
        / (if row == 0 || row + 1 == depth_samples {
            horizontal_scale
        } else {
            2.0 * horizontal_scale
        });
    let normal = glam::Vec3::new(-dx, 1.0, -dz).normalize().to_array();
    let weights = if splat_weights.is_empty() {
        [1.0, 0.0, 0.0, 0.0]
    } else {
        let raw = splat_weights[row * width_samples + column];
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
    Ok(RenderVertex {
        position: [
            column as f32 * horizontal_scale,
            height_at(column, row),
            row as f32 * horizontal_scale,
        ],
        normal,
        uv: [column as f32, row as f32],
        uv1: [column as f32, row as f32],
        uv2: [column as f32, row as f32],
        uv3: [column as f32, row as f32],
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
    })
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
        let width_samples = width as usize;
        let depth_samples = depth as usize;
        let height_at = |sample_x: usize, sample_z: usize| {
            f32::from(heights[sample_z * width_samples + sample_x]) * vertical_scale
        };
        let mut vertices = Vec::with_capacity(count);
        for row in 0..depth_samples {
            for column in 0..width_samples {
                vertices.push(terrain_vertex(
                    column,
                    row,
                    width_samples,
                    depth_samples,
                    horizontal_scale,
                    &height_at,
                    splat_weights,
                )?);
            }
        }
        let mut indices = Vec::with_capacity((width_samples - 1) * (depth_samples - 1) * 6);
        for row in 0..(depth_samples - 1) {
            for column in 0..(width_samples - 1) {
                // Terrain index buffers are u32-backed; a sample grid large
                // enough to overflow that space cannot fit in memory.
                #[allow(clippy::cast_possible_truncation)]
                let top_left = (row * width_samples + column) as u32;
                let top_right = top_left + 1;
                let bottom_left = top_left + width;
                let bottom_right = bottom_left + 1;
                indices.extend_from_slice(&[
                    top_left,
                    bottom_left,
                    top_right,
                    top_right,
                    bottom_left,
                    bottom_right,
                ]);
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
        assert!((mesh.vertices[0].normal[1] - 0.894_427_2).abs() < 0.001);
        assert!((mesh.vertices[0].normal[2] + 0.447_213_6).abs() < 0.001);
    }

    #[test]
    fn rejects_bad_splat_arrays_and_scales() {
        assert!(TerrainMesh::from_heightmap(&[0; 4], 2, 2, 1.0, 1.0, &[[1.0; 4]]).is_err());
        assert!(TerrainMesh::from_heightmap(&[0; 4], 2, 2, 0.0, 1.0, &[]).is_err());
    }
}
