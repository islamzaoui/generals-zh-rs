//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/hanim.cpp` and `w3d_file.h`.
//! W3D hierarchy decoder.

use crate::{W3dChunk, W3dError};

use super::super::{
    W3dHierarchy, W3dPivot,
    common::{child, ensure, f32_at, name, u32_at, vec3},
};
pub(in crate::assets) fn decode_hierarchy(root: &W3dChunk) -> Result<W3dHierarchy, W3dError> {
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
    for (index, pivot) in pivots.iter().enumerate() {
        if pivot.parent_index != u32::MAX
            && (pivot.parent_index as usize >= pivots.len() || pivot.parent_index as usize == index)
        {
            return Err(W3dError::InvalidPivotData);
        }
    }
    let mut state = vec![0_u8; pivots.len()];
    for start in 0..pivots.len() {
        let mut path = Vec::new();
        let mut current = start;
        while state[current] == 0 {
            state[current] = 1;
            path.push(current);
            let parent = pivots[current].parent_index;
            if parent == u32::MAX {
                break;
            }
            current = parent as usize;
        }
        if state[current] == 1 && pivots[current].parent_index != u32::MAX {
            return Err(W3dError::InvalidPivotData);
        }
        for index in path {
            state[index] = 2;
        }
    }

    let mut pivot_fixups = Vec::new();
    if let Some(bytes) = super::super::common::optional_child(root, 0x103) {
        let expected = pivots
            .len()
            .checked_mul(48)
            .ok_or(W3dError::InvalidPivotData)?;
        if bytes.len() != expected {
            return Err(W3dError::InvalidPivotData);
        }
        for matrix in bytes.chunks_exact(48) {
            pivot_fixups.push([
                vec3(matrix, 0),
                vec3(matrix, 12),
                vec3(matrix, 24),
                vec3(matrix, 36),
            ]);
        }
    }
    Ok(W3dHierarchy {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        pivot_count,
        center: vec3(data, 24),
        pivots,
        pivot_fixups,
        chunks: root.children.clone(),
    })
}
