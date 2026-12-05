//! Shared rider/ribbon geometry helpers for roads and bridges.

use glam::Mat4;

use crate::{GpuMesh, RenderError, RenderVertex, WgpuRenderer};

pub(super) fn upload(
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

pub(super) fn ribbon(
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
            // Ribbon index buffers are u32-backed; a ribbon large enough to
            // overflow that index space (2^31 points) cannot fit in memory.
            #[allow(clippy::cast_possible_truncation)]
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
