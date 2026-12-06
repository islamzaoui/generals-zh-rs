//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/sphereobj.h` and
//! `ringobj.h` (`W3dSphereStruct`, `W3dRingStruct`, `AlphaVectorStruct`).
//! Public sphere and ring render-object types.

use super::mesh_types::W3dShader;
use super::object_types::W3dEmitterScalarKey;
use crate::W3dChunk;

/// Animated alpha-vector value (`AlphaVectorStruct`): a quaternion
/// direction plus an intensity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dAlphaVector {
    /// Quaternion components in file order.
    pub angle: [f32; 4],
    /// Alpha intensity.
    pub intensity: f32,
}

/// One vec3 animation keyframe (color or scale channel).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dVectorKey {
    /// Key time in seconds.
    pub time: f32,
    /// RGB color or scale value.
    pub value: [f32; 3],
}

/// One vec2 animation keyframe (ring inner/outer scale channel).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dVec2Key {
    /// Key time in seconds.
    pub time: f32,
    /// Scale value.
    pub value: [f32; 2],
}

/// One alpha-vector animation keyframe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dAlphaVectorKey {
    /// Key time in seconds.
    pub time: f32,
    /// Alpha-vector value.
    pub value: W3dAlphaVector,
}

/// Procedural sphere render object (`W3dSphereStruct` plus its
/// color/alpha/scale/vector keyframe channels).
#[derive(Debug, Clone, PartialEq)]
pub struct W3dSphere {
    /// File format version.
    pub version: u32,
    /// Sphere attribute flags.
    pub attributes: u32,
    /// Fully qualified object name.
    pub name: String,
    /// Sphere center.
    pub center: [f32; 3],
    /// Sphere half-extents.
    pub extent: [f32; 3],
    /// Animation duration in seconds.
    pub anim_duration: f32,
    /// Default RGB color.
    pub default_color: [f32; 3],
    /// Default alpha.
    pub default_alpha: f32,
    /// Default scale.
    pub default_scale: [f32; 3],
    /// Default alpha vector.
    pub default_vector: W3dAlphaVector,
    /// Texture filename.
    pub texture_name: String,
    /// Fixed-function shader record.
    pub shader: W3dShader,
    /// Color channel keyframes.
    pub color_keys: Vec<W3dVectorKey>,
    /// Alpha channel keyframes.
    pub alpha_keys: Vec<W3dEmitterScalarKey>,
    /// Scale channel keyframes.
    pub scale_keys: Vec<W3dVectorKey>,
    /// Alpha-vector channel keyframes.
    pub vector_keys: Vec<W3dAlphaVectorKey>,
    /// Original sphere child chunks.
    pub chunks: Vec<W3dChunk>,
}

/// Procedural ring render object (`W3dRingStruct` plus its
/// color/alpha/inner-scale/outer-scale keyframe channels).
#[derive(Debug, Clone, PartialEq)]
pub struct W3dRing {
    /// File format version.
    pub version: u32,
    /// Ring attribute flags.
    pub attributes: u32,
    /// Fully qualified object name.
    pub name: String,
    /// Ring center.
    pub center: [f32; 3],
    /// Ring half-extents.
    pub extent: [f32; 3],
    /// Animation duration in seconds.
    pub anim_duration: f32,
    /// Default RGB color.
    pub default_color: [f32; 3],
    /// Default alpha.
    pub default_alpha: f32,
    /// Default inner scale.
    pub default_inner_scale: [f32; 2],
    /// Default outer scale.
    pub default_outer_scale: [f32; 2],
    /// Inner extent.
    pub inner_extent: [f32; 2],
    /// Outer extent.
    pub outer_extent: [f32; 2],
    /// Texture filename.
    pub texture_name: String,
    /// Fixed-function shader record.
    pub shader: W3dShader,
    /// Texture tile count.
    pub texture_tile_count: i32,
    /// Color channel keyframes.
    pub color_keys: Vec<W3dVectorKey>,
    /// Alpha channel keyframes.
    pub alpha_keys: Vec<W3dEmitterScalarKey>,
    /// Inner-scale channel keyframes.
    pub inner_scale_keys: Vec<W3dVec2Key>,
    /// Outer-scale channel keyframes.
    pub outer_scale_keys: Vec<W3dVec2Key>,
    /// Original ring child chunks.
    pub chunks: Vec<W3dChunk>,
}
