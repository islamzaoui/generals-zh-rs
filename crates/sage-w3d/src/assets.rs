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
    /// Decoded triangle records and face planes.
    pub triangles: Vec<W3dTriangle>,
    /// First texture-stage UV coordinates, with V converted to runtime convention.
    pub texcoords: Vec<[f32; 2]>,
    /// Per-triangle texture-coordinate indices where explicitly present.
    pub triangle_texcoord_indices: Vec<[u32; 3]>,
    /// First material-pass diffuse color values as RGBA bytes.
    pub vertex_colors: Vec<[u8; 4]>,
    /// Optional per-vertex skin bone indices.
    pub skin_influences: Vec<W3dSkinInfluence>,
    /// Texture filenames declared in the material table.
    pub textures: Vec<W3dTexture>,
    /// Vertex-material names declared in the material table.
    pub vertex_material_names: Vec<String>,
    /// Original child chunks, including unsupported materials and extensions.
    pub chunks: Vec<W3dChunk>,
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

/// Particle emitter header and decoded base parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dEmitter {
    /// File format version.
    pub version: u32,
    /// Emitter name.
    pub name: String,
    /// Version-one particle parameters, when present.
    pub info: Option<W3dEmitterInfo>,
    /// Raw version-two definition, when present.
    pub info_v2: Option<Vec<u8>>,
    /// Original emitter definition chunks for unported properties and keyframes.
    pub chunks: Vec<W3dChunk>,
}

/// Maximum number of decoded scalar values accepted in a single animation channel.
const MAX_ANIMATION_SAMPLES: usize = 1_048_576;

/// Decode supported W3D roots into typed metadata while retaining raw payloads.
///
/// # Errors
///
/// Returns an error for missing required chunks, truncated fixed headers, or
/// hierarchy pivot arrays whose byte length disagrees with the declared count.
pub fn decode_assets(chunks: &[W3dChunk]) -> Result<Vec<W3dAsset>, W3dError> {
    chunks.iter().map(decode_asset).collect()
}

fn decode_asset(root: &W3dChunk) -> Result<W3dAsset, W3dError> {
    match root.header.chunk_type {
        0x000 => decode_mesh(root).map(W3dAsset::Mesh),
        0x100 => decode_hierarchy(root).map(W3dAsset::Hierarchy),
        0x200 => decode_animation(root).map(W3dAsset::Animation),
        0x280 => decode_compressed_animation(root).map(W3dAsset::CompressedAnimation),
        0x700 => decode_hlod(root).map(W3dAsset::Hlod),
        0x740 => decode_box(root).map(W3dAsset::Box),
        0x500 => decode_emitter(root).map(W3dAsset::Emitter),
        kind => Ok(W3dAsset::Other {
            chunk_type: kind,
            children: root.children.clone(),
        }),
    }
}

fn child(root: &W3dChunk, kind: u32) -> Result<&[u8], W3dError> {
    root.children
        .iter()
        .find(|chunk| chunk.header.chunk_type == kind)
        .map(|chunk| chunk.data.as_slice())
        .ok_or(W3dError::MissingRequiredChunk {
            parent: root.header.chunk_type,
            child: kind,
        })
}

fn optional_child(root: &W3dChunk, kind: u32) -> Option<&[u8]> {
    root.children.iter().find(|chunk| chunk.header.chunk_type == kind)
        .map(|chunk| chunk.data.as_slice())
}

fn invalid_array(parent: u32, child: u32, element_size: usize, actual: usize) -> W3dError {
    W3dError::InvalidArraySize { parent, child, element_size, actual }
}

fn decode_vec3_array(data: &[u8], parent: u32, child: u32) -> Result<Vec<W3dVertex>, W3dError> {
    if data.len() % 12 != 0 { return Err(invalid_array(parent, child, 12, data.len())); }
    Ok(data.chunks_exact(12).map(|entry| W3dVertex { value: vec3(entry, 0) }).collect())
}

fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(
        data[offset..offset + 4]
            .try_into()
            .expect("validated header"),
    )
}
fn u16_at(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(
        data[offset..offset + 2]
            .try_into()
            .expect("validated header"),
    )
}
fn f32_at(data: &[u8], offset: usize) -> f32 {
    f32::from_bits(u32_at(data, offset))
}
fn vec3(data: &[u8], offset: usize) -> [f32; 3] {
    [
        f32_at(data, offset),
        f32_at(data, offset + 4),
        f32_at(data, offset + 8),
    ]
}
fn name(data: &[u8]) -> String {
    let end = data
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(data.len());
    String::from_utf8_lossy(&data[..end]).into_owned()
}
fn ensure(data: &[u8], expected: usize, parent: u32, child: u32) -> Result<(), W3dError> {
    if data.len() < expected {
        Err(W3dError::InvalidHeaderSize {
            parent,
            child,
            expected,
            actual: data.len(),
        })
    } else {
        Ok(())
    }
}

fn decode_mesh(root: &W3dChunk) -> Result<W3dMesh, W3dError> {
    let data = child(root, 0x1f)?;
    ensure(data, 116, root.header.chunk_type, 0x1f)?;
    let vertex_count = u32_at(data, 44);
    let triangle_count = u32_at(data, 40);
    let vertices = if let Some(bytes) = optional_child(root, 0x002) {
        let decoded = decode_vec3_array(bytes, 0x000, 0x002)?;
        if decoded.len() != vertex_count as usize {
            return Err(invalid_array(0x000, 0x002, 12, bytes.len()));
        }
        decoded
    } else {
        Vec::new()
    };
    let normals = if let Some(bytes) = optional_child(root, 0x003) {
        let decoded = decode_vec3_array(bytes, 0x000, 0x003)?;
        if decoded.len() != vertex_count as usize {
            return Err(invalid_array(0x000, 0x003, 12, bytes.len()));
        }
        decoded
    } else {
        Vec::new()
    };
    let triangles = if let Some(bytes) = optional_child(root, 0x020) {
        if bytes.len() % 32 != 0 { return Err(invalid_array(0x000, 0x020, 32, bytes.len())); }
        let parsed: Vec<W3dTriangle> = bytes.chunks_exact(32).map(|entry| W3dTriangle {
            vertex_indices: [u32_at(entry, 0), u32_at(entry, 4), u32_at(entry, 8)],
            attributes: u32_at(entry, 12), normal: vec3(entry, 16), distance: f32_at(entry, 28),
        }).collect();
        for (triangle_index, triangle) in parsed.iter().enumerate() {
            for index in triangle.vertex_indices {
                if index >= vertex_count {
                    return Err(W3dError::InvalidVertexIndex { triangle: triangle_index, index, vertex_count });
                }
            }
        }
        if parsed.len() != triangle_count as usize {
            return Err(invalid_array(0x000, 0x020, 32, bytes.len()));
        }
        parsed
    } else { Vec::new() };
    let skin_influences = if let Some(bytes) = optional_child(root, 0x00e) {
        if bytes.len() % 8 != 0 { return Err(invalid_array(0x000, 0x00e, 8, bytes.len())); }
        let parsed: Vec<_> = bytes.chunks_exact(8)
            .map(|entry| W3dSkinInfluence { bone_index: u16_at(entry, 0) }).collect();
        if parsed.len() != vertex_count as usize {
            return Err(invalid_array(0x000, 0x00e, 8, bytes.len()));
        }
        parsed
    } else { Vec::new() };

    let mut textures = Vec::new();
    if let Some(table) = root.children.iter().find(|c| c.header.chunk_type == 0x030) {
        for texture in table.children.iter().filter(|c| c.header.chunk_type == 0x031) {
            let texture_name = texture.children.iter().find(|c| c.header.chunk_type == 0x032)
                .map(|c| name(&c.data)).unwrap_or_default();
            let info = texture.children.iter().find(|c| c.header.chunk_type == 0x033);
            if let Some(info) = info {
                ensure(&info.data, 12, 0x031, 0x033)?;
                textures.push(W3dTexture {
                    name: texture_name, attributes: Some(u16_at(&info.data, 0)),
                    animation_type: Some(u16_at(&info.data, 2)),
                    frame_count: Some(u32_at(&info.data, 4)),
                    frame_rate: Some(f32_at(&info.data, 8)),
                });
            } else {
                textures.push(W3dTexture { name: texture_name, attributes: None,
                    animation_type: None, frame_count: None, frame_rate: None });
            }
        }
    }
    let mut vertex_material_names = Vec::new();
    if let Some(table) = root.children.iter().find(|c| c.header.chunk_type == 0x02a) {
        for material in table.children.iter().filter(|c| c.header.chunk_type == 0x02b) {
            if let Some(entry) = material.children.iter().find(|c| c.header.chunk_type == 0x02c) {
                vertex_material_names.push(name(&entry.data));
            }
        }
    }

    // Use the first material pass and first texture stage as the base UV set.
    let first_pass = root.children.iter().find(|c| c.header.chunk_type == 0x038);
    let first_stage = first_pass.and_then(|pass| pass.children.iter()
        .find(|c| c.header.chunk_type == 0x048));
    let texcoord_bytes = first_stage.and_then(|stage| stage.children.iter()
        .find(|c| c.header.chunk_type == 0x04a)).map(|chunk| chunk.data.as_slice());
    let texcoords = if let Some(bytes) = texcoord_bytes {
        if bytes.len() % 8 != 0 { return Err(invalid_array(0x000, 0x04a, 8, bytes.len())); }
        bytes.chunks_exact(8).map(|entry| [f32_at(entry, 0), 1.0 - f32_at(entry, 4)]).collect()
    } else { Vec::new() };
    let triangle_texcoord_indices = if let Some(bytes) = first_stage.and_then(|stage| stage.children.iter()
        .find(|c| c.header.chunk_type == 0x04b)).map(|chunk| chunk.data.as_slice()) {
        if bytes.len() % 12 != 0 { return Err(invalid_array(0x000, 0x04b, 12, bytes.len())); }
        let parsed: Vec<[u32; 3]> = bytes.chunks_exact(12)
            .map(|entry| [u32_at(entry, 0), u32_at(entry, 4), u32_at(entry, 8)]).collect();
        if parsed.len() != triangle_count as usize {
            return Err(invalid_array(0x000, 0x04b, 12, bytes.len()));
        }
        for (triangle_index, indices) in parsed.iter().enumerate() {
            for index in indices {
                if *index as usize >= texcoords.len() {
                    return Err(W3dError::InvalidTextureCoordinateIndex {
                        triangle: triangle_index, index: *index, texcoord_count: texcoords.len(),
                    });
                }
            }
        }
        parsed
    } else { Vec::new() };
    let vertex_colors = if let Some(bytes) = first_pass.and_then(|pass| pass.children.iter()
        .find(|c| c.header.chunk_type == 0x03b)).map(|chunk| chunk.data.as_slice()) {
        if bytes.len() != vertex_count as usize * 4 {
            return Err(invalid_array(0x000, 0x03b, 4, bytes.len()));
        }
        bytes.chunks_exact(4).map(|rgba| [rgba[0], rgba[1], rgba[2], rgba[3]]).collect()
    } else { Vec::new() };

    Ok(W3dMesh {
        version: u32_at(data, 0), attributes: u32_at(data, 4),
        name: name(&data[8..24]), container_name: name(&data[24..40]),
        triangle_count, vertex_count, material_count: u32_at(data, 48),
        damage_stage_count: u32_at(data, 52),
        sort_level: i32::from_le_bytes(data[56..60].try_into().expect("validated header")),
        prelit_version: u32_at(data, 60), vertex_channels: u32_at(data, 68),
        face_channels: u32_at(data, 72), bounds_min: vec3(data, 76),
        bounds_max: vec3(data, 88), sphere_center: vec3(data, 100),
        sphere_radius: f32_at(data, 112), vertices, normals, triangles,
        texcoords, triangle_texcoord_indices, vertex_colors, skin_influences,
        textures, vertex_material_names, chunks: root.children.clone(),
    })
}
fn decode_hierarchy(root: &W3dChunk) -> Result<W3dHierarchy, W3dError> {
    let data = child(root, 0x101)?;
    ensure(data, 36, 0x100, 0x101)?;
    let pivot_count = u32_at(data, 20);
    let pivots_data = child(root, 0x102)?;
    let expected = usize::try_from(pivot_count)
        .ok()
        .and_then(|n| n.checked_mul(60))
        .ok_or(W3dError::InvalidPivotData)?;
    if pivots_data.len() != expected {
        return Err(W3dError::InvalidHlodArray);
    }
    let mut pivots = Vec::with_capacity(pivot_count as usize);
    for p in pivots_data.chunks_exact(60) {
        pivots.push(W3dPivot {
            name: name(&p[..16]),
            parent_index: u32_at(p, 16),
            translation: vec3(p, 20),
            euler_angles: vec3(p, 32),
            rotation: [f32_at(p, 44), f32_at(p, 48), f32_at(p, 52), f32_at(p, 56)],
        });
    }
    Ok(W3dHierarchy {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        pivot_count,
        center: vec3(data, 24),
        pivots,
    })
}

fn decode_classic_channels(root: &W3dChunk) -> Result<Vec<W3dAnimationChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root.children.iter().filter(|c| c.header.chunk_type == 0x202) {
        let data = channel.data.as_slice();
        ensure(data, 16, root.header.chunk_type, 0x202)?;
        let first = u16_at(data, 0);
        let last = u16_at(data, 2);
        let vector_len = u16_at(data, 4);
        if last < first || vector_len == 0 || vector_len > 4 {
            return Err(invalid_array(root.header.chunk_type, 0x202, 4, data.len()));
        }
        let frames = usize::from(last - first) + 1;
        let count = frames.checked_mul(usize::from(vector_len))
            .filter(|count| *count <= MAX_ANIMATION_SAMPLES)
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x202, 4, data.len()))?;
        let expected = 12usize.checked_add(count.checked_mul(4).unwrap_or(usize::MAX))
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x202, 4, data.len()))?;
        if data.len() < expected { return Err(invalid_array(root.header.chunk_type, 0x202, expected, data.len())); }
        let mut values = Vec::with_capacity(frames);
        for frame in 0..frames {
            values.push((0..usize::from(vector_len))
                .map(|component| f32_at(data, 12 + (frame * usize::from(vector_len) + component) * 4))
                .collect());
        }
        result.push(W3dAnimationChannel {
            first_frame: first, last_frame: last, vector_len, flags: u16_at(data, 6),
            pivot: u16_at(data, 8), values,
        });
    }
    Ok(result)
}

fn decode_time_coded_channel(data: &[u8], parent: u32) -> Result<W3dCompressedChannel, W3dError> {
    ensure(data, 8, parent, 0x282)?;
    let count = usize::try_from(u32_at(data, 0))
        .map_err(|_| invalid_array(parent, 0x282, 4, data.len()))?;
    let vector_len = usize::from(data[6]);
    if vector_len == 0 || vector_len > 4
        || count.checked_mul(vector_len).filter(|n| *n <= MAX_ANIMATION_SAMPLES).is_none()
    {
        return Err(invalid_array(parent, 0x282, 4, data.len()));
    }
    let stride = 4usize.checked_add(vector_len.checked_mul(4).unwrap_or(usize::MAX))
        .ok_or_else(|| invalid_array(parent, 0x282, 4, data.len()))?;
    let expected = 8usize.checked_add(count.checked_mul(stride).unwrap_or(usize::MAX))
        .ok_or_else(|| invalid_array(parent, 0x282, stride, data.len()))?;
    if data.len() < expected { return Err(invalid_array(parent, 0x282, expected, data.len())); }
    let mut values = Vec::with_capacity(count);
    let mut time_codes = Vec::with_capacity(count);
    for key in 0..count {
        let offset = 8 + key * stride;
        time_codes.push(u32_at(data, offset));
        values.push((0..vector_len).map(|i| f32_at(data, offset + 4 + i * 4)).collect());
    }
    Ok(W3dCompressedChannel { pivot: u16_at(data, 4), flags: data[7], values, time_codes })
}

fn adaptive_filter(index: u8) -> f32 {
    const BASE: [f32; 16] = [0.00000001,0.0000001,0.000001,0.00001,0.0001,0.001,0.01,0.1,
        1.0,10.0,100.0,1000.0,10000.0,100000.0,1000000.0,10000000.0];
    if usize::from(index) < BASE.len() { BASE[usize::from(index)] }
    else {
        let ratio = f32::from(index - 16) / 240.0;
        1.0 - libm::sinf(90.0_f32.to_radians() * ratio)
    }
}

fn decode_adaptive_delta_channel(data: &[u8], parent: u32) -> Result<W3dCompressedChannel, W3dError> {
    ensure(data, 16, parent, 0x282)?;
    let frame_count = u32_at(data, 0) as usize;
    let pivot = u16_at(data, 4);
    let vector_len = usize::from(data[6]);
    if vector_len == 0 || vector_len > 4 || frame_count == 0
        || frame_count.checked_mul(vector_len).filter(|n| *n <= MAX_ANIMATION_SAMPLES).is_none()
    {
        return Err(invalid_array(parent, 0x282, 4, data.len()));
    }
    let scale = f32_at(data, 8);
    let base_start = 12;
    let base_bytes = vector_len * 4;
    let packet_count = (frame_count - 1).div_ceil(16);
    let packet_bytes = packet_count.checked_mul(vector_len)
        .and_then(|count| count.checked_mul(9))
        .ok_or_else(|| invalid_array(parent, 0x282, 9, data.len()))?;
    let expected = base_start.checked_add(base_bytes)
        .and_then(|size| size.checked_add(packet_bytes))
        .ok_or_else(|| invalid_array(parent, 0x282, 9, data.len()))?;
    if data.len() < expected { return Err(invalid_array(parent, 0x282, expected, data.len())); }
    let mut values = vec![vec![0.0; vector_len]; frame_count];
    for component in 0..vector_len {
        let mut current = f32_at(data, base_start + component * 4);
        values[0][component] = current;
        for frame in 1..frame_count {
            let packet = (frame - 1) / 16;
            let sample = (frame - 1) % 16;
            let offset = base_start + base_bytes + packet * vector_len * 9 + component * 9;
            let packed = data[offset + 1 + sample / 2];
            let nibble = if sample % 2 == 0 { packed & 0x0f } else { packed >> 4 };
            let signed = if nibble & 0x08 != 0 { i16::from(nibble) - 16 } else { i16::from(nibble) };
            current += f32::from(signed) * adaptive_filter(data[offset]) * scale;
            values[frame][component] = current;
        }
    }
    Ok(W3dCompressedChannel { pivot, flags: data[7], values, time_codes: Vec::new() })
}

fn decode_compressed_channels(root: &W3dChunk, flavor: u16)
    -> Result<Vec<W3dCompressedChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root.children.iter().filter(|c| c.header.chunk_type == 0x282) {
        result.push(match flavor {
            0 => decode_time_coded_channel(&channel.data, root.header.chunk_type)?,
            1 => decode_adaptive_delta_channel(&channel.data, root.header.chunk_type)?,
            _ => return Err(invalid_array(root.header.chunk_type, 0x282, 1, channel.data.len())),
        });
    }
    Ok(result)
}

fn decode_classic_bit_channels(root: &W3dChunk) -> Result<Vec<W3dBitChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root.children.iter().filter(|c| c.header.chunk_type == 0x203) {
        let data = channel.data.as_slice();
        ensure(data, 10, root.header.chunk_type, 0x203)?;
        let first = u16_at(data, 0);
        let last = u16_at(data, 2);
        if last < first {
            return Err(invalid_array(root.header.chunk_type, 0x203, 1, data.len()));
        }
        let frame_count = usize::from(last - first) + 1;
        if frame_count > MAX_ANIMATION_SAMPLES {
            return Err(invalid_array(root.header.chunk_type, 0x203, 1, data.len()));
        }
        let packed_bytes = frame_count.div_ceil(8);
        let expected = 9usize.checked_add(packed_bytes)
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x203, 1, data.len()))?;
        if data.len() < expected {
            return Err(invalid_array(root.header.chunk_type, 0x203, expected, data.len()));
        }
        let values = (0..frame_count).map(|frame| {
            data[9 + frame / 8] & (1 << (frame % 8)) != 0
        }).collect();
        result.push(W3dBitChannel {
            first_frame: first, last_frame: last, flags: u16_at(data, 4),
            pivot: u16_at(data, 6), default_value: data[8] != 0, values,
        });
    }
    Ok(result)
}

fn decode_compressed_bit_channels(root: &W3dChunk)
    -> Result<Vec<W3dCompressedBitChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root.children.iter().filter(|c| c.header.chunk_type == 0x283) {
        let data = channel.data.as_slice();
        ensure(data, 8, root.header.chunk_type, 0x283)?;
        let count = usize::try_from(u32_at(data, 0))
            .map_err(|_| invalid_array(root.header.chunk_type, 0x283, 4, data.len()))?;
        if count > MAX_ANIMATION_SAMPLES {
            return Err(invalid_array(root.header.chunk_type, 0x283, 4, data.len()));
        }
        let expected = 8usize.checked_add(count.checked_mul(4).unwrap_or(usize::MAX))
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x283, 4, data.len()))?;
        if data.len() < expected {
            return Err(invalid_array(root.header.chunk_type, 0x283, expected, data.len()));
        }
        let mut time_codes = Vec::with_capacity(count);
        let mut values = Vec::with_capacity(count);
        for index in 0..count {
            let encoded = u32_at(data, 8 + index * 4);
            time_codes.push(encoded & 0x7fff_ffff);
            values.push(encoded & 0x8000_0000 != 0);
        }
        result.push(W3dCompressedBitChannel {
            pivot: u16_at(data, 4),
            flags: data[6],
            default_value: data[7] != 0,
            time_codes,
            values,
        });
    }
    Ok(result)
}

fn decode_animation(root: &W3dChunk) -> Result<W3dAnimation, W3dError> {
    let data = child(root, 0x201)?;
    ensure(data, 44, 0x200, 0x201)?;
    Ok(W3dAnimation {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        hierarchy_name: name(&data[20..36]),
        frame_count: u32_at(data, 36),
        frame_rate: u32_at(data, 40),
        channels: root
            .children
            .iter()
            .filter(|c| matches!(c.header.chunk_type, 0x202 | 0x203))
            .cloned()
            .collect(),
        decoded_channels: decode_classic_channels(root)?,
        decoded_bit_channels: decode_classic_bit_channels(root)?,
    })
}

fn decode_compressed_animation(root: &W3dChunk) -> Result<W3dCompressedAnimation, W3dError> {
    let data = child(root, 0x281)?;
    ensure(data, 44, 0x280, 0x281)?;
    Ok(W3dCompressedAnimation {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        hierarchy_name: name(&data[20..36]),
        frame_count: u32_at(data, 36),
        frame_rate: u16_at(data, 40),
        flavor: u16_at(data, 42),
        channels: root
            .children
            .iter()
            .filter(|c| matches!(c.header.chunk_type, 0x282 | 0x283))
            .cloned()
            .collect(),
        decoded_channels: decode_compressed_channels(root, u16_at(data, 42))?,
        decoded_bit_channels: decode_compressed_bit_channels(root)?,
    })
}

fn decode_hlod_subobjects(
    array: &W3dChunk,
) -> Result<(f32, Vec<W3dHlodSubObject>), W3dError> {
    let header = child(array, 0x703)?;
    ensure(header, 8, array.header.chunk_type, 0x703)?;
    let count = u32_at(header, 0) as usize;
    let objects: Vec<_> = array.children.iter().filter(|c| c.header.chunk_type == 0x704).collect();
    if objects.len() != count { return Err(W3dError::InvalidHlodArray); }
    let mut models = Vec::with_capacity(count);
    for object in objects {
        ensure(&object.data, 68, array.header.chunk_type, 0x704)?;
        models.push(W3dHlodSubObject {
            bone_index: u32_at(&object.data, 0),
            name: name(&object.data[4..68]),
        });
    }
    Ok((f32_at(header, 4), models))
}

fn decode_hlod(root: &W3dChunk) -> Result<W3dHlod, W3dError> {
    let header = child(root, 0x701)?;
    ensure(header, 40, 0x700, 0x701)?;
    let lod_count = u32_at(header, 4);
    let arrays: Vec<_> = root.children.iter().filter(|c| c.header.chunk_type == 0x702).collect();
    if arrays.len() != lod_count as usize { return Err(W3dError::InvalidHlodArray); }
    let mut lods = Vec::with_capacity(arrays.len());
    for array in arrays {
        let (max_screen_size, models) = decode_hlod_subobjects(array)?;
        lods.push(W3dHlodLevel { max_screen_size, models });
    }
    let mut proxies = Vec::new();
    if let Some(proxy_array) = root.children.iter().find(|c| c.header.chunk_type == 0x706) {
        for proxy in proxy_array.children.iter().filter(|c| c.header.chunk_type == 0x704) {
            ensure(&proxy.data, 68, 0x706, 0x704)?;
            proxies.push(W3dHlodSubObject {
                bone_index: u32_at(&proxy.data, 0),
                name: name(&proxy.data[4..68]),
            });
        }
    }
    Ok(W3dHlod {
        version: u32_at(header, 0),
        lod_count,
        name: name(&header[8..24]),
        hierarchy_name: name(&header[24..40]),
        lods,
        proxies,
        chunks: root.children.clone(),
    })
}

fn decode_box(root: &W3dChunk) -> Result<W3dBox, W3dError> {
    // W3dRGBStruct is four bytes (RGB plus pad), followed by two vectors.
    ensure(&root.data, 68, 0x740, 0x740)?;
    Ok(W3dBox {
        version: u32_at(&root.data, 0),
        attributes: u32_at(&root.data, 4),
        name: name(&root.data[8..40]),
        color: [
            f32::from(root.data[40]) / 255.0,
            f32::from(root.data[41]) / 255.0,
            f32::from(root.data[42]) / 255.0,
        ],
        center: vec3(&root.data, 44),
        extent: vec3(&root.data, 56),
    })
}

fn decode_emitter(root: &W3dChunk) -> Result<W3dEmitter, W3dError> {
    let data = child(root, 0x501)?;
    ensure(data, 20, 0x500, 0x501)?;
    let info = optional_child(root, 0x503).map(|bytes| {
        ensure(bytes, 332, 0x500, 0x503)?;
        Ok::<W3dEmitterInfo, W3dError>(W3dEmitterInfo {
            texture_filename: name(&bytes[..260]),
            start_size: f32_at(bytes, 260),
            end_size: f32_at(bytes, 264),
            lifetime: f32_at(bytes, 268),
            emission_rate: f32_at(bytes, 272),
            max_emissions: f32_at(bytes, 276),
            velocity_random: f32_at(bytes, 280),
            position_random: f32_at(bytes, 284),
            fade_time: f32_at(bytes, 288),
            gravity: f32_at(bytes, 292),
            elasticity: f32_at(bytes, 296),
            velocity: vec3(bytes, 300),
            acceleration: vec3(bytes, 312),
            start_color: [bytes[324], bytes[325], bytes[326], bytes[327]],
            end_color: [bytes[328], bytes[329], bytes[330], bytes[331]],
        })
    }).transpose()?;
    Ok(W3dEmitter {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        info,
        info_v2: optional_child(root, 0x504).map(ToOwned::to_owned),
        chunks: root.children.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::W3dChunkHeader;

    fn leaf(kind: u32, data: Vec<u8>) -> W3dChunk {
        W3dChunk {
            header: W3dChunkHeader {
                chunk_type: kind,
                chunk_size: u32::try_from(data.len()).expect("test chunk fits in u32"),
            },
            children: vec![],
            data,
        }
    }
    fn container(kind: u32, children: Vec<W3dChunk>) -> W3dChunk {
        W3dChunk {
            header: W3dChunkHeader {
                chunk_type: kind,
                chunk_size: 0x8000_0000,
            },
            children,
            data: vec![],
        }
    }

    #[test]
    fn mesh_decodes_vertices_triangles_and_skin_bones() {
        let mut header = vec![0; 116];
        header[40..44].copy_from_slice(&1_u32.to_le_bytes());
        header[44..48].copy_from_slice(&3_u32.to_le_bytes());
        let mut vertices = Vec::new();
        for point in [[0.0_f32,0.0,0.0],[1.0,0.0,0.0],[0.0,1.0,0.0]] {
            for value in point { vertices.extend_from_slice(&value.to_le_bytes()); }
        }
        let mut triangle = vec![0; 32];
        triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
        triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
        triangle[24..28].copy_from_slice(&1.0_f32.to_le_bytes());
        let mut influences = Vec::new();
        for bone in [0_u16,1,2] {
            influences.extend_from_slice(&bone.to_le_bytes());
            influences.extend_from_slice(&[0;6]);
        }
        let root = container(0, vec![leaf(0x1f,header),leaf(0x002,vertices),
            leaf(0x020,triangle),leaf(0x00e,influences)]);
        let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else { panic!("mesh expected") };
        assert_eq!(mesh.vertices.len(),3);
        assert_eq!(mesh.vertices[1].value,[1.0,0.0,0.0]);
        assert_eq!(mesh.triangles[0].vertex_indices,[0,1,2]);
        assert_eq!(mesh.skin_influences[2].bone_index,2);
    }

    #[test]
    fn classic_bit_channel_decodes_frame_visibility() {
        let mut channel = vec![0; 10];
        channel[0..2].copy_from_slice(&2_u16.to_le_bytes());
        channel[2..4].copy_from_slice(&4_u16.to_le_bytes());
        channel[6..8].copy_from_slice(&7_u16.to_le_bytes());
        channel[8] = 1;
        channel[9] = 0b0000_0101;
        let root = container(0x200, vec![leaf(0x203, channel)]);
        let decoded = decode_classic_bit_channels(&root).unwrap();
        assert_eq!(decoded[0].pivot, 7);
        assert_eq!(decoded[0].values, [true, false, true]);
    }

    #[test]
    fn compressed_bit_channel_extracts_time_code_state_bit() {
        let mut channel = vec![0; 16];
        channel[0..4].copy_from_slice(&2_u32.to_le_bytes());
        channel[4..6].copy_from_slice(&3_u16.to_le_bytes());
        channel[8..12].copy_from_slice(&5_u32.to_le_bytes());
        channel[12..16].copy_from_slice(&(0x8000_0000_u32 | 9).to_le_bytes());
        let root = container(0x280, vec![leaf(0x283, channel)]);
        let decoded = decode_compressed_bit_channels(&root).unwrap();
        assert_eq!(decoded[0].pivot, 3);
        assert_eq!(decoded[0].time_codes, [5, 9]);
        assert_eq!(decoded[0].values, [false, true]);
    }

    #[test]
    fn adaptive_delta_channel_decodes_signed_nibbles() {
        let mut channel = vec![0; 12 + 4 + 9];
        channel[0..4].copy_from_slice(&2_u32.to_le_bytes());
        channel[4..6].copy_from_slice(&3_u16.to_le_bytes());
        channel[6] = 1;
        channel[8..12].copy_from_slice(&1.0_f32.to_le_bytes());
        channel[12..16].copy_from_slice(&2.0_f32.to_le_bytes());
        channel[16] = 8;
        channel[17] = 0x01;
        let decoded = decode_adaptive_delta_channel(&channel, 0x280).unwrap();
        assert_eq!(decoded.pivot,3);
        assert_eq!(decoded.values[0],[2.0]);
        assert_eq!(decoded.values[1],[3.0]);
    }

    #[test]
    fn mesh_header_decodes_inventory_and_bounds() {
        let mut h = vec![0; 116];
        h[8..12].copy_from_slice(b"Tank");
        h[40..44].copy_from_slice(&12_u32.to_le_bytes());
        h[44..48].copy_from_slice(&24_u32.to_le_bytes());
        h[76..80].copy_from_slice(&(-1.0_f32).to_le_bytes());
        let decoded = decode_asset(&container(0, vec![leaf(0x1f, h)])).unwrap();
        let W3dAsset::Mesh(mesh) = decoded else {
            panic!("mesh expected")
        };
        assert_eq!(mesh.name, "Tank");
        assert_eq!(mesh.triangle_count, 12);
        assert_eq!(mesh.vertex_count, 24);
        assert_eq!(mesh.bounds_min[0], -1.0);
    }

    #[test]
    fn mesh_decodes_first_pass_uvs_and_diffuse_vertex_colors() {
        let mut header = vec![0; 116];
        header[40..44].copy_from_slice(&1_u32.to_le_bytes());
        header[44..48].copy_from_slice(&3_u32.to_le_bytes());
        let mut vertices = Vec::new();
        for point in [[0.0_f32,0.0,0.0],[1.0,0.0,0.0],[0.0,1.0,0.0]] {
            for value in point { vertices.extend_from_slice(&value.to_le_bytes()); }
        }
        let mut triangle = vec![0; 32];
        triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
        triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
        let mut uv_bytes = Vec::new();
        for uv in [[0.0_f32,0.0],[1.0,0.0],[0.0,1.0]] {
            for value in uv { uv_bytes.extend_from_slice(&value.to_le_bytes()); }
        }
        let mut face_uvs = Vec::new();
        for index in [0_u32,1,2] { face_uvs.extend_from_slice(&index.to_le_bytes()); }
        let colors = [255_u8,0,0,255, 0,255,0,255, 0,0,255,255].to_vec();
        let stage = container(0x48, vec![leaf(0x4a, uv_bytes), leaf(0x4b, face_uvs)]);
        let pass = container(0x38, vec![leaf(0x3b, colors), stage]);
        let root = container(0, vec![
            leaf(0x1f, header), leaf(0x002, vertices), leaf(0x020, triangle), pass,
        ]);
        let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else { panic!("mesh expected") };
        assert_eq!(mesh.texcoords, [[0.0,1.0],[1.0,1.0],[0.0,0.0]]);
        assert_eq!(mesh.triangle_texcoord_indices[0], [0,1,2]);
        assert_eq!(mesh.vertex_colors[1], [0,255,0,255]);
    }

    #[test]
    fn hlod_decodes_lod_thresholds_bone_links_and_proxy_names() {
        let mut header = vec![0; 40];
        header[0..4].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
        header[4..8].copy_from_slice(&1_u32.to_le_bytes());
        header[8..12].copy_from_slice(b"Unit");
        header[24..27].copy_from_slice(b"Rig");
        let mut lod_header = vec![0; 8];
        lod_header[0..4].copy_from_slice(&1_u32.to_le_bytes());
        lod_header[4..8].copy_from_slice(&128.0_f32.to_le_bytes());
        let mut subobject = vec![0; 68];
        subobject[0..4].copy_from_slice(&4_u32.to_le_bytes());
        subobject[4..8].copy_from_slice(b"Body");
        let lod = container(0x702, vec![leaf(0x703, lod_header), leaf(0x704, subobject.clone())]);
        let proxy = container(0x706, vec![leaf(0x704, subobject)]);
        let root = container(0x700, vec![leaf(0x701, header), lod, proxy]);
        let W3dAsset::Hlod(hlod) = decode_asset(&root).unwrap() else { panic!("HLOD expected") };
        assert_eq!(hlod.name, "Unit");
        assert_eq!(hlod.hierarchy_name, "Rig");
        assert_eq!(hlod.lods[0].max_screen_size, 128.0);
        assert_eq!(hlod.lods[0].models[0].bone_index, 4);
        assert_eq!(hlod.proxies[0].name, "Body");
    }

    #[test]
    fn box_decodes_packed_rgb_and_aligned_vectors() {
        let mut data = vec![0; 68];
        data[0..4].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
        data[40..44].copy_from_slice(&[255,128,0,0]);
        data[44..48].copy_from_slice(&1.0_f32.to_le_bytes());
        data[48..52].copy_from_slice(&2.0_f32.to_le_bytes());
        data[52..56].copy_from_slice(&3.0_f32.to_le_bytes());
        let decoded = decode_asset(&leaf(0x740, data)).unwrap();
        let W3dAsset::Box(box_asset) = decoded else { panic!("box expected") };
        assert_eq!(box_asset.color, [1.0, 128.0 / 255.0, 0.0]);
        assert_eq!(box_asset.center, [1.0, 2.0, 3.0]);
    }

    #[test]
    fn emitter_decodes_version_one_particle_properties() {
        let mut header = vec![0; 20];
        header[0..4].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
        header[4..8].copy_from_slice(b"Fire");
        let mut info = vec![0; 332];
        info[260..264].copy_from_slice(&2.5_f32.to_le_bytes());
        info[264..268].copy_from_slice(&0.5_f32.to_le_bytes());
        info[324..328].copy_from_slice(&[255,64,0,255]);
        info[328..332].copy_from_slice(&[255,255,255,0]);
        let root = container(0x500, vec![leaf(0x501, header), leaf(0x503, info)]);
        let W3dAsset::Emitter(emitter) = decode_asset(&root).unwrap() else { panic!("emitter expected") };
        let particle = emitter.info.unwrap();
        assert_eq!(particle.start_size, 2.5);
        assert_eq!(particle.start_color, [255,64,0,255]);
        assert_eq!(particle.end_color, [255,255,255,0]);
    }

    #[test]
    fn hierarchy_decodes_pivots_and_root_marker() {
        let mut h = vec![0; 36];
        h[4..7].copy_from_slice(b"Rig");
        h[20..24].copy_from_slice(&1_u32.to_le_bytes());
        let mut p = vec![0; 60];
        p[..4].copy_from_slice(b"Root");
        p[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        let decoded =
            decode_asset(&container(0x100, vec![leaf(0x101, h), leaf(0x102, p)])).unwrap();
        let W3dAsset::Hierarchy(rig) = decoded else {
            panic!("hierarchy expected")
        };
        assert_eq!(rig.pivots[0].name, "Root");
        assert_eq!(rig.pivots[0].parent_index, u32::MAX);
    }

    #[test]
    fn rejects_pivot_count_mismatch() {
        let mut h = vec![0; 36];
        h[20..24].copy_from_slice(&2_u32.to_le_bytes());
        let root = container(0x100, vec![leaf(0x101, h), leaf(0x102, vec![0; 60])]);
        assert_eq!(decode_asset(&root), Err(W3dError::InvalidPivotData));
    }

    #[test]
    fn animation_headers_decode_classic_and_compressed_metadata() {
        let mut h = vec![0; 44];
        h[4..8].copy_from_slice(b"Walk");
        h[20..23].copy_from_slice(b"Rig");
        h[36..40].copy_from_slice(&30_u32.to_le_bytes());
        h[40..44].copy_from_slice(&30_u32.to_le_bytes());
        let decoded = decode_asset(&container(0x200, vec![leaf(0x201, h.clone())])).unwrap();
        let W3dAsset::Animation(anim) = decoded else {
            panic!("animation expected")
        };
        assert_eq!(anim.frame_count, 30);
        assert_eq!(anim.frame_rate, 30);
        let decoded = decode_asset(&container(0x280, vec![leaf(0x281, h)])).unwrap();
        let W3dAsset::CompressedAnimation(anim) = decoded else {
            panic!("compressed animation expected")
        };
        assert_eq!(anim.frame_rate, 30);
    }

    #[test]
    fn box_and_emitter_headers_decode() {
        let mut b = vec![0; 76];
        b[8..12].copy_from_slice(b"Box1");
        let decoded = decode_asset(&leaf(0x740, b)).unwrap();
        let W3dAsset::Box(box_data) = decoded else {
            panic!("box expected")
        };
        assert_eq!(box_data.name, "Box1");
        let mut e = vec![0; 20];
        e[4..9].copy_from_slice(b"Smoke");
        let decoded = decode_asset(&container(0x500, vec![leaf(0x501, e)])).unwrap();
        let W3dAsset::Emitter(emitter) = decoded else {
            panic!("emitter expected")
        };
        assert_eq!(emitter.name, "Smoke");
    }
}
