use bytemuck::{Pod, Zeroable};

use crate::RenderError;

/// Maximum number of bone matrices bound for a single mesh.
pub const MAX_SKIN_BONES: usize = 128;

/// Pinned WW3D2 supports two texture stages in each of its four material passes.
pub const MAX_W3D_TEXTURE_STAGES: usize = 2;

pub(crate) fn validate_w3d_texture_stage_count(count: usize) -> Result<(), RenderError> {
    if count > MAX_W3D_TEXTURE_STAGES {
        return Err(RenderError::InvalidMesh(format!(
            "W3D material pass has {count} texture stages; pinned WW3D2 supports at most {MAX_W3D_TEXTURE_STAGES}"
        )));
    }
    Ok(())
}

/// Interleaved vertex layout shared by 3D meshes and generated render batches.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct RenderVertex {
    /// Object-space position.
    pub position: [f32; 3],
    /// Object-space normal.
    pub normal: [f32; 3],
    /// Texture coordinates.
    pub uv: [f32; 2],
    /// Texture coordinates for W3D texture stage one.
    pub uv1: [f32; 2],
    /// Texture coordinates for W3D texture stage two.
    pub uv2: [f32; 2],
    /// Texture coordinates for W3D texture stage three.
    pub uv3: [f32; 2],
    /// Vertex color and alpha.
    pub color: [f32; 4],
    /// Per-vertex ambient material color.
    pub ambient: [f32; 3],
    /// Per-vertex emissive material color.
    pub emissive: [f32; 3],
    /// Per-vertex specular color for secondary-gradient shading.
    pub specular: [f32; 3],
    /// Four normalized terrain splat weights; zero for ordinary meshes.
    pub splat_weights: [f32; 4],
    /// Single W3D bone index; defaults to identity bone zero.
    pub bone_index: u32,
    /// Runtime mapper IDs for stages zero and one; lane two stores mapper flags and lane three stores shininess bits.
    pub mapper_codes: [u32; 4],
    /// Mapper parameters for texture stage zero.
    pub mapper_params0: [f32; 4],
    /// Mapper parameters for texture stage one.
    pub mapper_params1: [f32; 4],
    /// Extended mapper parameters for texture stage zero.
    pub mapper_extra_params0: [f32; 4],
    /// Extended mapper parameters for texture stage one.
    pub mapper_extra_params1: [f32; 4],
    /// W3D vertex-material attribute bits affecting lighting and color.
    pub material_flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MapperConfig {
    pub(super) code: u32,
    pub(super) params: [f32; 4],
    pub(super) extra: [f32; 4],
    pub(super) flags: u32,
}

impl Default for MapperConfig {
    fn default() -> Self {
        Self {
            code: 0,
            params: [1.0, 1.0, 0.0, 0.0],
            extra: [1.0, 1.0, 0.0, 0.0],
            flags: 0,
        }
    }
}

impl RenderVertex {
    /// Creates an unskinned white vertex without terrain splat weights.
    #[must_use]
    pub const fn new(position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> Self {
        Self {
            position,
            normal,
            uv,
            uv1: uv,
            uv2: uv,
            uv3: uv,
            color: [1.0; 4],
            ambient: [1.0; 3],
            emissive: [0.0; 3],
            specular: [0.0; 3],
            splat_weights: [0.0; 4],
            bone_index: 0,
            mapper_codes: [0; 4],
            mapper_params0: [1.0, 1.0, 0.0, 0.0],
            mapper_params1: [1.0, 1.0, 0.0, 0.0],
            mapper_extra_params0: [1.0, 1.0, 0.0, 0.0],
            mapper_extra_params1: [1.0, 1.0, 0.0, 0.0],
            material_flags: 0,
        }
    }
}
