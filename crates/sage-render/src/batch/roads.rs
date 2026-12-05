//! Road and bridge ribbon meshes generated from route polylines.

use glam::Mat4;

use crate::{GpuMesh, RenderError, RenderVertex, WgpuRenderer};

use super::ribbon::{ribbon, upload};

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
