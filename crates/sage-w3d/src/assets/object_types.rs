//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/w3d_file.h` HLOD, box and emitter records.
//! Public HLOD, collision box, and particle-emitter types.

use super::mesh_types::W3dShader;
use crate::W3dChunk;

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

/// Null-object metadata (`W3dNullObjectStruct`): a named placeholder used
/// to make meshes disappear at lower LOD levels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dNullObject {
    /// File format version.
    pub version: u32,
    /// Object attributes (currently unused upstream).
    pub attributes: u32,
    /// Padding words retained from the file.
    pub pad: [u32; 2],
    /// Fully qualified object name (`<container>.<name>`).
    pub name: String,
}

/// One hierarchy-model connection (`W3dHModelNodeStruct`): a render object
/// attached to a hierarchy pivot. The full runtime name is
/// `<model name>.<render object name>` (upstream prefixes it when loading).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dHModelConnection {
    /// Chunk that carried this connection: node (`0x302`), collision node
    /// (`0x303`), or skin node (`0x304`).
    pub chunk_type: u32,
    /// Render-object name exactly as stored in the file.
    pub name: String,
    /// Hierarchy pivot index. For pre-3.0 files this has the upstream
    /// loader fixup applied (stored index + 1, with `0xFFFF` becoming 0),
    /// per `hmdldef.cpp` `read_connection`.
    pub pivot_index: u16,
}

/// Hierarchy model: a named set of render objects attached to the pivots of
/// a hierarchy (`hmdldef.cpp` `HModelDefClass`).
#[derive(Debug, Clone, PartialEq)]
pub struct W3dHModel {
    /// File format version.
    pub version: u32,
    /// Model name.
    pub name: String,
    /// Hierarchy (base pose) name.
    pub hierarchy_name: String,
    /// Declared connection count from the header.
    pub num_connections: u16,
    /// Connections in file order.
    pub connections: Vec<W3dHModelConnection>,
    /// Optional snap points attached to the model.
    pub points: Vec<[f32; 3]>,
    /// Original hierarchy-model child chunks.
    pub chunks: Vec<W3dChunk>,
}

/// One LOD-model entry (`W3dLODStruct`).
#[derive(Debug, Clone, PartialEq)]
pub struct W3dLod {
    /// Render-object name for this level.
    pub name: String,
    /// Artist switching distance to the next-higher resolution
    /// (upstream `ResUpDist`).
    pub min_distance: f32,
    /// Artist switching distance to the next-lower resolution
    /// (upstream `ResDownDist`).
    pub max_distance: f32,
}

/// LOD model: interchangeable render objects ordered by expected rendering
/// cost (`distlod.cpp` `DistLODDefClass`).
#[derive(Debug, Clone, PartialEq)]
pub struct W3dLodModel {
    /// File format version.
    pub version: u32,
    /// Model name.
    pub name: String,
    /// Declared number of LOD entries.
    pub num_lods: u16,
    /// LOD entries in file order.
    pub lods: Vec<W3dLod>,
    /// Optional snap points attached to the model.
    pub points: Vec<[f32; 3]>,
    /// Original LOD-model child chunks.
    pub chunks: Vec<W3dChunk>,
}

/// Dazzle (glare/flare) object: two strings in the file
/// (`GeneralsMD/Code/Libraries/Source/WWVegas/WW3D2/dazzle.cpp`
/// `DazzlePrototypeClass::Load_W3D`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dDazzle {
    /// Dazzle name (`<container>.<object>`).
    pub name: String,
    /// Dazzle type name, looked up in `dazzle.ini` upstream.
    pub type_name: String,
    /// Original dazzle child chunks.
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
    /// Original box payload, including any trailing format extensions.
    pub raw_data: Vec<u8>,
}

/// Base particle-emitter parameters from `W3D_CHUNK_EMITTER_INFO`.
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
    /// UTF-8-lossy view of the original application-defined parameter.
    pub string_parameter: String,
    /// Original parameter bytes, retained losslessly.
    pub string_parameter_bytes: Vec<u8>,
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
    /// Reserved header word retained from the file.
    pub reserved: u32,
}

/// Texture-frame keyframe channel for animated particle sheets.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dEmitterFrameAnimation {
    /// Random starting frame offset.
    pub random: f32,
    /// Texture frame keyframes.
    pub keys: Vec<W3dEmitterScalarKey>,
    /// Reserved header words retained from the file.
    pub reserved: [u32; 2],
}

/// Blur-time keyframe channel for line-group particle tails.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dEmitterBlurAnimation {
    /// Random initial blur time.
    pub random: f32,
    /// Blur duration keyframes.
    pub keys: Vec<W3dEmitterScalarKey>,
    /// Reserved header word retained from the file.
    pub reserved: u32,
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

/// One aggregate sub-object attachment (`W3dAggregateSubobjectStruct`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct W3dAggregateSubobject {
    /// Name of the sub-object render object to attach.
    pub name: String,
    /// Name of the hierarchy bone it attaches to.
    pub bone_name: String,
}

/// Texture animation parameters (`W3dTextureInfoStruct`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct W3dTextureParams {
    /// Texture flags.
    pub attributes: u16,
    /// Texture animation logic.
    pub animation_type: u16,
    /// Number of animation frames (1 if not animated).
    pub frame_count: u32,
    /// Texture animation frames per second.
    pub frame_rate: f32,
}

/// One aggregate texture replacement (`W3dTextureReplacerStruct`).
#[derive(Debug, Clone, PartialEq)]
pub struct W3dTextureReplacer {
    /// Mesh path entries (15 fixed slots of 32 bytes).
    pub mesh_path: Vec<String>,
    /// Bone path entries (15 fixed slots of 32 bytes).
    pub bone_path: Vec<String>,
    /// Texture name being replaced.
    pub old_texture_name: String,
    /// Replacement texture name.
    pub new_texture_name: String,
    /// Parameters applied to the replacement texture.
    pub texture_params: W3dTextureParams,
}

/// Aggregate misc/class info (`W3dAggregateMiscInfo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W3dAggregateClassInfo {
    /// Original class identifier that created the aggregate.
    pub original_class_id: u32,
    /// Misc flags (e.g. `W3D_AGGREGATE_FORCE_SUB_OBJ_LOD`).
    pub flags: u32,
    /// Reserved values retained from the file.
    pub reserved: [u32; 3],
}

/// Aggregate asset: a hierarchy model plus sub-objects attached to its bones
/// (`agg_def.cpp` `AggregateDefClass`).
#[derive(Debug, Clone, PartialEq)]
pub struct W3dAggregate {
    /// File format version.
    pub version: u32,
    /// Aggregate name.
    pub name: String,
    /// Base hierarchy-model name.
    pub base_model_name: String,
    /// Sub-object attachments in file order.
    pub subobjects: Vec<W3dAggregateSubobject>,
    /// Texture replacements in file order.
    pub texture_replacers: Vec<W3dTextureReplacer>,
    /// Optional class/misc info.
    pub class_info: Option<W3dAggregateClassInfo>,
    /// Original aggregate child chunks.
    pub chunks: Vec<W3dChunk>,
}

/// A collection placeholder or transform node: a versioned 4x3 transform
/// followed by a name (`W3dPlaceholderStruct` / `W3dTransformNodeStruct`).
#[derive(Debug, Clone, PartialEq)]
pub struct W3dCollectionPlacedObject {
    /// Record format version.
    pub version: u32,
    /// Direct dump of a MAX 3x4 matrix, retained row-major as stored.
    pub transform: [[f32; 3]; 4],
    /// Referenced object or file name.
    pub name: String,
}

/// Collection of render-object names generated from a multi-mesh export
/// (`collect.cpp` `CollectionDefClass`).
#[derive(Debug, Clone, PartialEq)]
pub struct W3dCollection {
    /// File format version.
    pub version: u32,
    /// Collection name.
    pub name: String,
    /// Declared render-object count from the header.
    pub render_object_count: u32,
    /// Object-name strings in file order.
    pub object_names: Vec<String>,
    /// Placeholder (proxy) records in file order.
    pub placeholders: Vec<W3dCollectionPlacedObject>,
    /// Transform-node records in file order.
    pub transforms: Vec<W3dCollectionPlacedObject>,
    /// Optional snap points (`W3D_CHUNK_POINTS`) attached to the collection.
    pub points: Vec<[f32; 3]>,
    /// Original collection child chunks.
    pub chunks: Vec<W3dChunk>,
}
