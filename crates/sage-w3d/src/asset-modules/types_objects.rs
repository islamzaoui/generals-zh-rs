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
