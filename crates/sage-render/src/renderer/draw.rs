use sage_w3d::W3dShader;

use crate::mesh::GpuMesh;
use crate::texture::{GpuTexture, GpuTextureSet};

/// One GPU mesh and optional albedo texture to draw.
pub struct MeshDraw<'a> {
    /// Geometry to submit.
    pub mesh: &'a GpuMesh,
    /// Albedo texture, or the renderer white texture when absent.
    pub texture: Option<&'a GpuTexture>,
    /// Optional four-layer texture set used by terrain splatting.
    pub texture_set: Option<&'a GpuTextureSet>,
    /// Optional decoded W3D fixed-function shader state.
    pub shader: Option<W3dShader>,
    /// Number of active W3D texture stages (zero selects the default single-texture path).
    pub stage_count: u32,
}
