//! W3D mesh axis-aligned bounding-box collision tree decoder.

use crate::{W3dChunk, W3dError};

use super::{
    common::{child, ensure, f32_at, invalid_array, u32_at, vec3},
    W3dAabTree, W3dAabTreeNode,
};

pub(super) fn decode_aab_tree(root: &W3dChunk, triangle_count: usize)
    -> Result<W3dAabTree, W3dError> {
    let header = child(root, 0x091)?;
    ensure(header, 32, 0x090, 0x091)?;
    let node_count = u32_at(header, 0);
    let polygon_count = u32_at(header, 4);
    if polygon_count as usize != triangle_count {
        return Err(W3dError::InvalidAabTree);
    }

    let index_bytes = child(root, 0x092)?;
    let expected_indices = usize::try_from(polygon_count).ok()
        .and_then(|count| count.checked_mul(4))
        .ok_or(W3dError::InvalidAabTree)?;
    if index_bytes.len() != expected_indices {
        return Err(invalid_array(0x090, 0x092, 4, index_bytes.len()));
    }
    let polygon_indices: Vec<u32> = index_bytes.chunks_exact(4)
        .map(|entry| u32_at(entry, 0)).collect();
    if polygon_indices.iter().any(|index| *index as usize >= triangle_count) {
        return Err(W3dError::InvalidAabTree);
    }

    let node_bytes = child(root, 0x093)?;
    let expected_nodes = usize::try_from(node_count).ok()
        .and_then(|count| count.checked_mul(32))
        .ok_or(W3dError::InvalidAabTree)?;
    if node_bytes.len() != expected_nodes {
        return Err(invalid_array(0x090, 0x093, 32, node_bytes.len()));
    }
    let nodes: Vec<W3dAabTreeNode> = node_bytes.chunks_exact(32).map(|entry| W3dAabTreeNode {
        min: vec3(entry, 0),
        max: vec3(entry, 12),
        front_or_poly0: u32_at(entry, 24),
        back_or_poly_count: u32_at(entry, 28),
    }).collect();

    for node in &nodes {
        if node.is_leaf() {
            let first = (node.front_or_poly0 & 0x7fff_ffff) as usize;
            let count = node.back_or_poly_count as usize;
            if first.checked_add(count).is_none_or(|end| end > polygon_indices.len()) {
                return Err(W3dError::InvalidAabTree);
            }
        } else if node.front_or_poly0 as usize >= nodes.len()
            || node.back_or_poly_count as usize >= nodes.len()
        {
            return Err(W3dError::InvalidAabTree);
        }
    }

    Ok(W3dAabTree {
        node_count,
        polygon_count,
        polygon_indices,
        nodes,
    })
}
