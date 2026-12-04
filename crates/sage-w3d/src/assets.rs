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
    /// Original child chunks, including geometry and materials.
    pub chunks: Vec<W3dChunk>,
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
    Ok(W3dMesh {
        version: u32_at(data, 0),
        attributes: u32_at(data, 4),
        name: name(&data[8..24]),
        container_name: name(&data[24..40]),
        triangle_count: u32_at(data, 40),
        vertex_count: u32_at(data, 44),
        material_count: u32_at(data, 48),
        damage_stage_count: u32_at(data, 52),
        sort_level: i32::from_le_bytes(data[56..60].try_into().expect("validated header")),
        prelit_version: u32_at(data, 60),
        vertex_channels: u32_at(data, 68),
        face_channels: u32_at(data, 72),
        bounds_min: vec3(data, 76),
        bounds_max: vec3(data, 88),
        sphere_center: vec3(data, 100),
        sphere_radius: f32_at(data, 112),
        chunks: root.children.clone(),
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
