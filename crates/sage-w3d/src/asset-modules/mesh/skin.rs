//! Ported from: Core/Libraries/Source/WWVegas/WW3D2/meshgeometry.cpp and `w3d_file.h`.
//! W3D mesh skin influence decoder.

use crate::W3dError;

use super::super::{
    W3dSkinInfluence,
    common::{invalid_array, optional_child, u16_at},
};

use crate::W3dChunk;

/// Decodes per-vertex skin bone influence data (chunk type 0x00e).
pub(super) fn decode_skin(
    root: &W3dChunk,
    vertex_count: usize,
) -> Result<Vec<W3dSkinInfluence>, W3dError> {
    let Some(bytes) = optional_child(root, 0x00e) else {
        return Ok(Vec::new());
    };
    if bytes.len() % 8 != 0 {
        return Err(invalid_array(0x000, 0x00e, 8, bytes.len()));
    }
    let parsed: Vec<_> = bytes
        .chunks_exact(8)
        .map(|entry| W3dSkinInfluence {
            bone_index: u16_at(entry, 0),
        })
        .collect();
    if parsed.len() != vertex_count {
        return Err(invalid_array(0x000, 0x00e, 8, bytes.len()));
    }
    Ok(parsed)
}
