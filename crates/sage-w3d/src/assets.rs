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
#[derive(Debug, Clone, PartialEq, Eq)]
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
}

/// HLOD object with retained LOD, aggregate, and proxy definitions.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dHlod {
    /// Original HLOD child chunks.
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

/// Particle emitter header and retained definition chunks.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dEmitter {
    /// File format version.
    pub version: u32,
    /// Emitter name.
    pub name: String,
    /// Original emitter definition chunks.
    pub chunks: Vec<W3dChunk>,
}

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
        0x700 => Ok(W3dAsset::Hlod(W3dHlod {
            chunks: root.children.clone(),
        })),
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
    let vertices = optional_child(root, 0x002)
        .map(|bytes| decode_vec3_array(bytes, 0x000, 0x002)).transpose()?.unwrap_or_default();
    if !vertices.is_empty() && vertices.len() != vertex_count as usize {
        return Err(invalid_array(0x000, 0x002, 12, vertices.len() * 12));
    }
    let normals = optional_child(root, 0x003)
        .map(|bytes| decode_vec3_array(bytes, 0x000, 0x003)).transpose()?.unwrap_or_default();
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
        if !parsed.is_empty() && parsed.len() != triangle_count as usize {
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
        skin_influences, textures, vertex_material_names, chunks: root.children.clone(),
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
        return Err(W3dError::InvalidPivotData);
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
        if last < first || vector_len == 0 { return Err(invalid_array(root.header.chunk_type, 0x202, 4, data.len())); }
        let frames = usize::from(last - first) + 1;
        let count = frames.checked_mul(usize::from(vector_len))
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
    ensure(data, 12, parent, 0x282)?;
    let count = u32_at(data, 0) as usize;
    let vector_len = usize::from(data[6]);
    if vector_len == 0 { return Err(invalid_array(parent, 0x282, 4, data.len())); }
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
    if vector_len == 0 || vector_len > 4 || frame_count == 0 {
        return Err(invalid_array(parent, 0x282, 4, data.len()));
    }
    let scale = f32_at(data, 8);
    let base_start = 12;
    let base_bytes = vector_len * 4;
    let packet_count = (frame_count - 1).div_ceil(16);
    let packet_bytes = packet_count * vector_len * 9;
    let expected = base_start + base_bytes + packet_bytes;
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
    })
}

fn decode_box(root: &W3dChunk) -> Result<W3dBox, W3dError> {
    ensure(&root.data, 76, 0x740, 0x740)?;
    Ok(W3dBox {
        version: u32_at(&root.data, 0),
        attributes: u32_at(&root.data, 4),
        name: name(&root.data[8..40]),
        color: vec3(&root.data, 40),
        center: vec3(&root.data, 52),
        extent: vec3(&root.data, 64),
    })
}

fn decode_emitter(root: &W3dChunk) -> Result<W3dEmitter, W3dError> {
    let data = child(root, 0x501)?;
    ensure(data, 20, 0x500, 0x501)?;
    Ok(W3dEmitter {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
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
\n        fn mesh_header_decodes_inventory_and_bounds() {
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
