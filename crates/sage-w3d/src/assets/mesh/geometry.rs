//! Ported from: Core/Libraries/Source/WWVegas/WW3D2/meshgeometry.cpp and `w3d_file.h`.
//! W3D mesh vertex and triangle data decoders.

use crate::W3dError;

use super::super::common::{invalid_array, u32_at};

/// Decodes an array of 32-bit indices from a chunk's data payload.
pub(super) fn decode_indices(
    parent: u32,
    chunk_type: u32,
    data: &[u8],
    expected_count: usize,
) -> Result<Vec<u32>, W3dError> {
    if data.len() % 4 != 0 {
        return Err(invalid_array(parent, chunk_type, 4, data.len()));
    }
    let values: Vec<u32> = data.chunks_exact(4).map(|entry| u32_at(entry, 0)).collect();
    if (expected_count == 0 && !values.is_empty())
        || (expected_count != 0 && values.len() != 1 && values.len() != expected_count)
    {
        return Err(invalid_array(parent, chunk_type, 4, data.len()));
    }
    Ok(values)
}

/// Decodes an RGBA color array (4 bytes per element).
pub(super) fn decode_rgba(
    parent: u32,
    chunk_type: u32,
    data: &[u8],
    count: usize,
) -> Result<Vec<[u8; 4]>, W3dError> {
    let expected = count
        .checked_mul(4)
        .ok_or_else(|| invalid_array(parent, chunk_type, 4, data.len()))?;
    if data.len() != expected {
        return Err(invalid_array(parent, chunk_type, 4, data.len()));
    }
    Ok(data
        .chunks_exact(4)
        .map(|p| [p[0], p[1], p[2], p[3]])
        .collect())
}

/// Decodes an RGB color array (4 bytes per element, discarding the alpha byte).
pub(super) fn decode_rgb(
    parent: u32,
    chunk_type: u32,
    data: &[u8],
    count: usize,
) -> Result<Vec<[u8; 3]>, W3dError> {
    let expected = count
        .checked_mul(4)
        .ok_or_else(|| invalid_array(parent, chunk_type, 4, data.len()))?;
    if data.len() != expected {
        return Err(invalid_array(parent, chunk_type, 4, data.len()));
    }
    Ok(data.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect())
}
