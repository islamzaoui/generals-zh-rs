//! Typed metadata decoding for W3D render-object chunk families.

use crate::{W3dChunk, W3dError};

/// A decoded top-level W3D render asset.
#[derive(Debug, Clone, PartialEq)]
pub enum W3dAsset {
    /// Mesh metadata and retained geometry chunks.
    Mesh(W3dMesh),
    /// Skeleton hierarchy and bind-pose pivots.
    Hierarchy(W3dHierarchy),
    /// Uncompressed animation metadata and retained channels.
    Animation(W3dAnimation),
    /// Compressed animation metadata and retained channels.
    CompressedAnimation(W3dCompressedAnimation),
    /// Hierarchical LOD object.
    Hlod(W3dHlod),
    /// Collision box.
    Box(W3dBox),
    /// Particle emitter.
    Emitter(W3dEmitter),
    /// Unrecognized root retained without interpretation.
    Other {
        /// Unrecognized root chunk identifier.
        chunk_type: u32,
        /// Original child chunks retained without interpretation.
        children: Vec<W3dChunk>,
    },
}

/// Mesh inventory and bounding-volume metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dMesh {
    /// File format version.
    pub version: u32,
    /// Attribute flags.
    pub attributes: u32,
    /// Mesh name.
    pub name: String,
    /// Owning container name.
    pub container_name: String,
    /// Declared triangle count.
    pub triangle_count: u32,
    /// Declared vertex count.
    pub vertex_count: u32,
    /// Declared material count.
    pub material_count: u32,
    /// Declared damage-stage count.
    pub damage_stage_count: u32,
    /// Static sort level.
    pub sort_level: i32,
    /// Prelighting tool version.
    pub prelit_version: u32,
    /// Per-vertex channel flags.
    pub vertex_channels: u32,
    /// Per-face channel flags.
    pub face_channels: u32,
    /// Minimum bounding-box corner.
    pub bounds_min: [f32; 3],
    /// Maximum bounding-box corner.
    pub bounds_max: [f32; 3],
    /// Bounding-sphere center.
    pub sphere_center: [f32; 3],
    /// Bounding-sphere radius.
    pub sphere_radius: f32,
    /// Decoded object-space vertex positions.
    pub vertices: Vec<W3dVertex>,
    /// Decoded object-space vertex normals.
    pub normals: Vec<W3dVertex>,
    /// Decoded object-space vertex tangents.
    pub tangents: Vec<W3dVertex>,
    /// Decoded object-space vertex binormals.
    pub binormals: Vec<W3dVertex>,
    /// Per-vertex shade indices.
    pub vertex_shade_indices: Vec<u32>,
    /// Optional original mesh user text.
    pub user_text: Option<String>,
    /// Decoded triangle records and face planes.
    pub triangles: Vec<W3dTriangle>,
    /// Optional axis-aligned collision/culling tree.
    pub aab_tree: Option<W3dAabTree>,
    /// First texture-stage UV coordinates, with V converted to runtime convention.
    pub texcoords: Vec<[f32; 2]>,
    /// Per-triangle texture-coordinate indices where explicitly present.
    pub triangle_texcoord_indices: Vec<[u32; 3]>,
    /// First material-pass diffuse color values as RGBA bytes.
    pub vertex_colors: Vec<[u8; 4]>,
    /// Optional per-vertex skin bone indices.
    pub skin_influences: Vec<W3dSkinInfluence>,
    /// Declared material/pass inventory, when present.
    pub material_info: Option<W3dMaterialInfo>,
    /// Decoded fixed-function shader records.
    pub shaders: Vec<W3dShader>,
    /// Decoded programmable FX shader names and opaque constants.
    pub fx_shaders: Vec<W3dFxShader>,
    /// Decoded vertex materials and fixed-function properties.
    pub vertex_materials: Vec<W3dVertexMaterial>,
    /// Decoded material passes and their stage bindings.
    pub material_passes: Vec<W3dMaterialPass>,
    /// Texture filenames declared in the material table.
    pub textures: Vec<W3dTexture>,
    /// Vertex-material names declared in the material table.
    pub vertex_material_names: Vec<String>,
    /// Original child chunks, including unsupported materials and extensions.
    pub chunks: Vec<W3dChunk>,
}




/// One node in a W3D axis-aligned bounding-box collision tree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dAabTreeNode {
    /// Minimum corner of the node bounds.
    pub min: [f32; 3],
    /// Maximum corner of the node bounds.
    pub max: [f32; 3],
    /// Child index for internal nodes, or first polygon index with the high bit set.
    pub front_or_poly0: u32,
    /// Back child index for internal nodes, or polygon count for leaf nodes.
    pub back_or_poly_count: u32,
}

impl W3dAabTreeNode {
    /// Returns whether this node is a leaf containing polygon references.
    #[must_use]
    pub const fn is_leaf(self) -> bool { self.front_or_poly0 & 0x8000_0000 != 0 }
}

/// Axis-aligned collision/culling tree attached to a W3D mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dAabTree {
    /// Number of tree nodes.
    pub node_count: u32,
    /// Number of source mesh polygons.
    pub polygon_count: u32,
    /// Reordered triangle indices referenced by leaf nodes.
    pub polygon_indices: Vec<u32>,
    /// Tree nodes in file order.
    pub nodes: Vec<W3dAabTreeNode>,
}

/// Material counts declared by the material inventory chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W3dMaterialInfo {
    /// Number of material passes.
    pub pass_count: u32,
    /// Number of vertex materials.
    pub vertex_material_count: u32,
    /// Number of shader records.
    pub shader_count: u32,
    /// Number of texture records.
    pub texture_count: u32,
}


/// One programmable W3D FX shader definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dFxShader {
    /// FX shader name.
    pub name: String,
    /// Technique index selected by the W3D asset.
    pub technique: u8,
    /// Raw FX shader constant chunks retained without interpretation.
    pub raw_constants: Vec<Vec<u8>>,
}

/// One 16-byte fixed-function W3D shader record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct W3dShader {
    /// Depth comparison enum value.
    pub depth_compare: u8,
    /// Depth write enable flag.
    pub depth_mask: u8,
    /// Legacy color mask byte.
    pub color_mask: u8,
    /// Destination blend function.
    pub destination_blend: u8,
    /// Legacy fog function byte.
    pub fog_function: u8,
    /// Primary gradient operation.
    pub primary_gradient: u8,
    /// Secondary gradient operation.
    pub secondary_gradient: u8,
    /// Source blend function.
    pub source_blend: u8,
    /// Whether texturing is enabled.
    pub texturing: u8,
    /// Detail color operation.
    pub detail_color_function: u8,
    /// Detail alpha operation.
    pub detail_alpha_function: u8,
    /// Legacy shader preset.
    pub shader_preset: u8,
    /// Whether alpha testing is enabled.
    pub alpha_test: u8,
    /// Post-detail color operation.
    pub post_detail_color_function: u8,
    /// Post-detail alpha operation.
    pub post_detail_alpha_function: u8,
    /// Reserved byte.
    pub reserved: u8,
}

/// Fixed-function material properties stored in a W3D vertex-material record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dVertexMaterialInfo {
    /// Material flags and texture-coordinate mapper flags.
    pub attributes: u32,
    /// Ambient RGB color.
    pub ambient: [u8; 3],
    /// Diffuse RGB color.
    pub diffuse: [u8; 3],
    /// Specular RGB color.
    pub specular: [u8; 3],
    /// Emissive RGB color.
    pub emissive: [u8; 3],
    /// Specular shininess.
    pub shininess: f32,
    /// Material opacity.
    pub opacity: f32,
    /// Material translucency.
    pub translucency: f32,
}

/// A named W3D vertex material and its optional mapper arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dVertexMaterial {
    /// Vertex-material name.
    pub name: String,
    /// Decoded fixed-function properties.
    pub info: Option<W3dVertexMaterialInfo>,
    /// First-stage texture mapper arguments.
    pub mapper_args0: Option<String>,
    /// Second-stage texture mapper arguments.
    pub mapper_args1: Option<String>,
}

/// One texture stage inside a W3D material pass.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dTextureStage {
    /// One texture ID shared by the pass or one ID per triangle.
    pub texture_ids: Vec<u32>,
    /// Stage UV coordinates, with V converted to runtime convention.
    pub texcoords: Vec<[f32; 2]>,
    /// Per-triangle indices into the decoded stage UV array.
    pub triangle_texcoord_indices: Vec<[u32; 3]>,
}

/// One material pass and its vertex, face, and texture-stage bindings.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dMaterialPass {
    /// Vertex-material IDs, either one ID or one per vertex.
    pub vertex_material_ids: Vec<u32>,
    /// Shader IDs, either one ID or one per triangle.
    pub shader_ids: Vec<u32>,
    /// Optional FX shader IDs.
    pub fx_shader_ids: Vec<u32>,
    /// Per-vertex diffuse color values (RGBA).
    pub diffuse_colors: Vec<[u8; 4]>,
    /// Per-vertex diffuse illumination values (RGB).
    pub diffuse_illumination: Vec<[u8; 3]>,
    /// Per-vertex specular color values (RGB).
    pub specular_colors: Vec<[u8; 3]>,
    /// Texture stages in this pass.
    pub texture_stages: Vec<W3dTextureStage>,
}

/// A decoded W3D vertex position or normal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dVertex {
    /// XYZ components in file coordinate order.
    pub value: [f32; 3],
}

/// A decoded W3D triangle, including its face plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dTriangle {
    /// Three indices into the mesh vertex array.
    pub vertex_indices: [u32; 3],
    /// Westwood face flags, including the surface type.
    pub attributes: u32,
    /// Face-plane normal.
    pub normal: [f32; 3],
    /// Face-plane distance.
    pub distance: f32,
}

/// One W3D skin influence, stored per vertex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W3dSkinInfluence {
    /// Index of the hierarchy pivot controlling this vertex.
    pub bone_index: u16,
}

/// A W3D texture reference declared by a mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dTexture {
    /// Texture filename as stored in the W3D material table.
    pub name: String,
    /// Optional texture flags.
    pub attributes: Option<u16>,
    /// Optional texture animation type.
    pub animation_type: Option<u16>,
    /// Optional texture animation frame count.
    pub frame_count: Option<u32>,
    /// Optional texture animation rate.
    pub frame_rate: Option<f32>,
}

/// A decoded vector channel from a classic W3D animation.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dAnimationChannel {
    /// First frame represented by this channel.
    pub first_frame: u16,
    /// Last frame represented by this channel.
    pub last_frame: u16,
    /// Number of floats in each sample.
    pub vector_len: u16,
    /// Channel type (translation, rotation, or quaternion component).
    pub flags: u16,
    /// Hierarchy pivot affected by this channel.
    pub pivot: u16,
    /// Per-frame sample vectors.
    pub values: Vec<Vec<f32>>,
}

/// A decoded channel from either W3D compressed-animation flavor.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dCompressedChannel {
    /// Hierarchy pivot affected by this channel.
    pub pivot: u16,
    /// Channel type.
    pub flags: u8,
    /// Decoded per-frame or per-key sample vectors.
    pub values: Vec<Vec<f32>>,
    /// Time codes for the time-coded flavor; empty for adaptive-delta.
    pub time_codes: Vec<u32>,
}

/// A classic per-frame visibility or boolean channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dBitChannel {
    /// First frame represented by the channel.
    pub first_frame: u16,
    /// Last frame represented by the channel.
    pub last_frame: u16,
    /// Channel flags.
    pub flags: u16,
    /// Hierarchy pivot affected by the channel.
    pub pivot: u16,
    /// State outside the represented frame interval.
    pub default_value: bool,
    /// Decoded state for each frame from first through last.
    pub values: Vec<bool>,
}

/// A compressed time-coded visibility channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dCompressedBitChannel {
    /// Hierarchy pivot affected by the channel.
    pub pivot: u16,
    /// Channel flags.
    pub flags: u8,
    /// State outside the represented time-code entries.
    pub default_value: bool,
    /// Time values with the high state bit removed.
    pub time_codes: Vec<u32>,
    /// State associated with each time code.
    pub values: Vec<bool>,
}

/// One hierarchy pivot in bind pose.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dPivot {
    /// Pivot name.
    pub name: String,
    /// Parent pivot index; `u32::MAX` means root.
    pub parent_index: u32,
    /// Bind-pose translation.
    pub translation: [f32; 3],
    /// Bind-pose Euler angles.
    pub euler_angles: [f32; 3],
    /// Bind-pose quaternion in file order.
    pub rotation: [f32; 4],
}

/// Skeleton hierarchy and decoded bind-pose pivots.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dHierarchy {
    /// File format version.
    pub version: u32,
    /// Hierarchy name.
    pub name: String,
    /// Declared pivot count.
    pub pivot_count: u32,
    /// Hierarchy center.
    pub center: [f32; 3],
    /// Decoded pivots.
    pub pivots: Vec<W3dPivot>,
}

/// Uncompressed animation header and channel chunks.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dAnimation {
    /// File format version.
    pub version: u32,
    /// Animation name.
    pub name: String,
    /// Associated hierarchy name.
    pub hierarchy_name: String,
    /// Number of frames.
    pub frame_count: u32,
    /// Frames per second.
    pub frame_rate: u32,
    /// Original animation channel chunks.
    pub channels: Vec<W3dChunk>,
    /// Fully decoded vector channels.
    pub decoded_channels: Vec<W3dAnimationChannel>,
    /// Fully decoded visibility and boolean channels.
    pub decoded_bit_channels: Vec<W3dBitChannel>,
}

/// Compressed animation header and channel chunks.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dCompressedAnimation {
    /// File format version.
    pub version: u32,
    /// Animation name.
    pub name: String,
    /// Associated hierarchy name.
    pub hierarchy_name: String,
    /// Number of frames.
    pub frame_count: u32,
    /// Frames per second.
    pub frame_rate: u16,
    /// Compression flavor.
    pub flavor: u16,
    /// Original compressed channel chunks.
    pub channels: Vec<W3dChunk>,
    /// Decoded time-coded or adaptive-delta vector channels.
    pub decoded_channels: Vec<W3dCompressedChannel>,
    /// Decoded time-coded visibility channels.
    pub decoded_bit_channels: Vec<W3dCompressedBitChannel>,
}

/// A model attached to a hierarchy bone in an HLOD level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dHlodSubObject {
    /// Hierarchy pivot index.
    pub bone_index: u32,
    /// Fully qualified render object name.
    pub name: String,
}

/// One level-of-detail array in an HLOD object.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dHlodLevel {
    /// Screen-size threshold for selecting this level.
    pub max_screen_size: f32,
    /// Render sub-objects in this level.
    pub models: Vec<W3dHlodSubObject>,
}

/// Hierarchical LOD asset and its hierarchy-to-model references.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dHlod {
    /// File format version.
    pub version: u32,
    /// Declared number of LOD levels.
    pub lod_count: u32,
    /// HLOD render-object name.
    pub name: String,
    /// Associated hierarchy name.
    pub hierarchy_name: String,
    /// Decoded LOD arrays.
    pub lods: Vec<W3dHlodLevel>,
    /// Aggregate child arrays attached to the hierarchy.
    pub aggregates: Vec<W3dHlodLevel>,
    /// Proxy objects retained as typed bone/name references.
    pub proxies: Vec<W3dHlodSubObject>,
    /// Original HLOD child chunks, including aggregate data.
    pub chunks: Vec<W3dChunk>,
}

/// Collision box metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dBox {
    /// File format version.
    pub version: u32,
    /// Attribute flags.
    pub attributes: u32,
    /// Fully qualified object name.
    pub name: String,
    /// RGB color.
    pub color: [f32; 3],
    /// Box center.
    pub center: [f32; 3],
    /// Box half-extents.
    pub extent: [f32; 3],
}

/// Base particle-emitter parameters from W3D_CHUNK_EMITTER_INFO.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dEmitterInfo {
    /// Texture filename.
    pub texture_filename: String,
    /// Initial particle size.
    pub start_size: f32,
    /// Final particle size.
    pub end_size: f32,
    /// Particle lifetime in seconds.
    pub lifetime: f32,
    /// Emission rate.
    pub emission_rate: f32,
    /// Maximum particle emissions.
    pub max_emissions: f32,
    /// Randomized particle velocity factor.
    pub velocity_random: f32,
    /// Randomized particle position factor.
    pub position_random: f32,
    /// Particle fade duration.
    pub fade_time: f32,
    /// Gravity applied to particles.
    pub gravity: f32,
    /// Collision elasticity.
    pub elasticity: f32,
    /// Initial velocity vector.
    pub velocity: [f32; 3],
    /// Acceleration vector.
    pub acceleration: [f32; 3],
    /// Initial RGBA color.
    pub start_color: [u8; 4],
    /// Final RGBA color.
    pub end_color: [u8; 4],
}


/// Parameters used by W3D's randomized particle creation and velocity systems.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dVolumeRandomizer {
    /// Randomizer class identifier.
    pub class_id: u32,
    /// First randomizer parameter.
    pub value1: f32,
    /// Second randomizer parameter.
    pub value2: f32,
    /// Third randomizer parameter.
    pub value3: f32,
    /// Reserved values retained from the file.
    pub reserved: [u32; 4],
}

/// Decoded version-two particle-emitter properties.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dEmitterInfoV2 {
    /// Number of particles emitted in each burst.
    pub burst_size: u32,
    /// Particle creation-volume randomizer.
    pub creation_volume: W3dVolumeRandomizer,
    /// Particle velocity randomizer.
    pub velocity_randomizer: W3dVolumeRandomizer,
    /// Velocity directed outward from the creation origin.
    pub outward_velocity: f32,
    /// Inherited velocity factor.
    pub inherited_velocity: f32,
    /// Particle rendering shader state.
    pub shader: W3dShader,
    /// Particle render mode.
    pub render_mode: u32,
    /// Texture frame-grid mode.
    pub frame_mode: u32,
    /// Reserved values retained from the file.
    pub reserved: [u32; 6],
}

/// One particle color keyframe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dEmitterColorKey {
    /// Time position within the particle lifetime.
    pub time: f32,
    /// RGBA color.
    pub color: [u8; 4],
}

/// One particle scalar keyframe for opacity or size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dEmitterScalarKey {
    /// Time position within the particle lifetime.
    pub time: f32,
    /// Opacity or particle size at this time.
    pub value: f32,
}

/// Decoded animated particle properties and their randomization ranges.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dEmitterProperties {
    /// Per-channel random color range.
    pub color_random: [u8; 4],
    /// Random opacity amount.
    pub opacity_random: f32,
    /// Random size amount.
    pub size_random: f32,
    /// Reserved values retained from the property header.
    pub reserved: [u32; 4],
    /// Color animation keyframes.
    pub color_keys: Vec<W3dEmitterColorKey>,
    /// Opacity animation keyframes.
    pub opacity_keys: Vec<W3dEmitterScalarKey>,
    /// Size animation keyframes.
    pub size_keys: Vec<W3dEmitterScalarKey>,
}

/// Additional delayed-start metadata for a particle emitter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dEmitterExtraInfo {
    /// Time offset before the emitter starts.
    pub future_start_time: f32,
    /// Reserved values retained from the file.
    pub padding: [u32; 9],
}

/// User-defined emitter metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dEmitterUserData {
    /// Application-defined emitter user-data type.
    pub kind: u32,
    /// UTF-8-lossy string parameter retained as a string.
    pub string_parameter: String,
}


/// Fixed-width rendering and motion settings for line particle emitters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dEmitterLineProperties {
    /// Emitter line-rendering flags.
    pub flags: u32,
    /// Line subdivision level.
    pub subdivision_level: u32,
    /// Noise displacement amplitude.
    pub noise_amplitude: f32,
    /// Intersections beyond this factor are not merged.
    pub merge_abort_factor: f32,
    /// Texture tiling factor.
    pub texture_tile_factor: f32,
    /// U texture scroll speed.
    pub u_per_second: f32,
    /// V texture scroll speed.
    pub v_per_second: f32,
    /// Reserved values retained from the file.
    pub reserved: [u32; 9],
}

/// Rotation keyframe channel for particle orientation.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dEmitterRotation {
    /// Random starting rotational velocity.
    pub random: f32,
    /// Random starting orientation.
    pub orientation_random: f32,
    /// Rotational velocity keyframes.
    pub keys: Vec<W3dEmitterScalarKey>,
}

/// Texture-frame keyframe channel for animated particle sheets.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dEmitterFrameAnimation {
    /// Random starting frame offset.
    pub random: f32,
    /// Texture frame keyframes.
    pub keys: Vec<W3dEmitterScalarKey>,
}

/// Blur-time keyframe channel for line-group particle tails.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dEmitterBlurAnimation {
    /// Random initial blur time.
    pub random: f32,
    /// Blur duration keyframes.
    pub keys: Vec<W3dEmitterScalarKey>,
}

/// Particle emitter header and decoded parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dEmitter {
    /// File format version.
    pub version: u32,
    /// Emitter name.
    pub name: String,
    /// Version-one particle parameters, when present.
    pub info: Option<W3dEmitterInfo>,
    /// Decoded version-two particle parameters, when present.
    pub info_v2: Option<W3dEmitterInfoV2>,
    /// Animated and randomized particle properties, when present.
    pub properties: Option<W3dEmitterProperties>,
    /// Delayed-start metadata, when present.
    pub extra_info: Option<W3dEmitterExtraInfo>,
    /// User-defined emitter metadata chunks.
    pub user_data: Vec<W3dEmitterUserData>,
    /// Optional line-rendering settings.
    pub line_properties: Option<W3dEmitterLineProperties>,
    /// Optional particle rotation animation.
    pub rotation: Option<W3dEmitterRotation>,
    /// Optional texture-frame animation.
    pub frame_animation: Option<W3dEmitterFrameAnimation>,
    /// Optional line blur-time animation.
    pub blur_animation: Option<W3dEmitterBlurAnimation>,
    /// Original emitter definition chunks for unported properties and keyframes.
    pub chunks: Vec<W3dChunk>,
}

#[path = "asset-modules/common.rs"]
mod common;
#[path = "asset-modules/mesh.rs"]
mod mesh;
#[path = "asset-modules/collision.rs"]
mod collision;
#[path = "asset-modules/animation.rs"]
mod animation;
#[path = "asset-modules/objects.rs"]
mod objects;
pub(super) use animation::{
    decode_adaptive_delta_channel,
    decode_classic_bit_channels,
    decode_compressed_bit_channels,
};
#[cfg(test)]
#[path = "asset-modules/tests.rs"]
mod tests;

/// Maximum number of decoded scalar values accepted in a single animation channel.
const MAX_ANIMATION_SAMPLES: usize = 1_048_576;

pub fn decode_assets(chunks: &[W3dChunk]) -> Result<Vec<W3dAsset>, W3dError> {
    chunks.iter().map(decode_asset).collect()
}

fn decode_asset(root: &W3dChunk) -> Result<W3dAsset, W3dError> {
    match root.header.chunk_type {
        0x000 => mesh::decode_mesh(root).map(W3dAsset::Mesh),
        0x100 => animation::decode_hierarchy(root).map(W3dAsset::Hierarchy),
        0x200 => animation::decode_animation(root).map(W3dAsset::Animation),
        0x280 => animation::decode_compressed_animation(root).map(W3dAsset::CompressedAnimation),
        0x700 => objects::decode_hlod(root).map(W3dAsset::Hlod),
        0x740 => objects::decode_box(root).map(W3dAsset::Box),
        0x500 => objects::decode_emitter(root).map(W3dAsset::Emitter),
        kind => Ok(W3dAsset::Other { chunk_type: kind, children: root.children.clone() }),
    }
}
