//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/aabtree.cpp` and `w3d_file.h`.
//! W3D mesh axis-aligned bounding-box collision tree decoder.

use crate::{W3dChunk, W3dError};

use super::{
    W3dAabTree, W3dAabTreeNode,
    common::{child, ensure, invalid_array, u32_at, vec3},
};

fn decode_header(root: &W3dChunk, triangle_count: usize) -> Result<(u32, u32), W3dError> {
    let header = child(root, 0x091)?;
    ensure(header, 32, 0x090, 0x091)?;
    let node_count = u32_at(header, 0);
    let polygon_count = u32_at(header, 4);
    if polygon_count as usize != triangle_count {
        return Err(W3dError::InvalidAabTree);
    }
    Ok((node_count, polygon_count))
}

fn decode_polygon_indices(
    root: &W3dChunk,
    polygon_count: u32,
    triangle_count: usize,
) -> Result<Vec<u32>, W3dError> {
    let index_bytes = child(root, 0x092)?;
    let expected_indices = usize::try_from(polygon_count)
        .ok()
        .and_then(|count| count.checked_mul(4))
        .ok_or(W3dError::InvalidAabTree)?;
    if index_bytes.len() != expected_indices {
        return Err(invalid_array(0x090, 0x092, 4, index_bytes.len()));
    }
    let polygon_indices: Vec<u32> = index_bytes
        .chunks_exact(4)
        .map(|entry| u32_at(entry, 0))
        .collect();
    if polygon_indices
        .iter()
        .any(|index| *index as usize >= triangle_count)
    {
        return Err(W3dError::InvalidAabTree);
    }
    Ok(polygon_indices)
}

fn decode_nodes(root: &W3dChunk, node_count: u32) -> Result<Vec<W3dAabTreeNode>, W3dError> {
    let node_bytes = child(root, 0x093)?;
    let expected_nodes = usize::try_from(node_count)
        .ok()
        .and_then(|count| count.checked_mul(32))
        .ok_or(W3dError::InvalidAabTree)?;
    if node_bytes.len() != expected_nodes {
        return Err(invalid_array(0x090, 0x093, 32, node_bytes.len()));
    }
    Ok(node_bytes
        .chunks_exact(32)
        .map(|entry| W3dAabTreeNode {
            min: vec3(entry, 0),
            max: vec3(entry, 12),
            front_or_poly0: u32_at(entry, 24),
            back_or_poly_count: u32_at(entry, 28),
        })
        .collect())
}

fn validate_polygon_coverage(
    polygon_indices: &[u32],
    triangle_count: usize,
) -> Result<(), W3dError> {
    let mut seen_polygons = vec![false; triangle_count];
    for index in polygon_indices {
        let slot = &mut seen_polygons[*index as usize];
        if *slot {
            return Err(W3dError::InvalidAabTree);
        }
        *slot = true;
    }
    if seen_polygons.iter().any(|seen| !seen) {
        return Err(W3dError::InvalidAabTree);
    }
    Ok(())
}

fn validate_node_graph(nodes: &[W3dAabTreeNode], polygon_indices: &[u32]) -> Result<(), W3dError> {
    let mut leaf_coverage = vec![false; polygon_indices.len()];
    let mut parent_counts = vec![0_u8; nodes.len()];
    for node in nodes {
        if node
            .min
            .iter()
            .zip(node.max)
            .any(|(min, max)| !min.is_finite() || !max.is_finite() || *min > max)
        {
            return Err(W3dError::InvalidAabTree);
        }
        if node.is_leaf() {
            let first = (node.front_or_poly0 & 0x7fff_ffff) as usize;
            let count = node.back_or_poly_count as usize;
            let end = first
                .checked_add(count)
                .filter(|end| *end <= polygon_indices.len())
                .ok_or(W3dError::InvalidAabTree)?;
            for covered in &mut leaf_coverage[first..end] {
                if *covered {
                    return Err(W3dError::InvalidAabTree);
                }
                *covered = true;
            }
        } else {
            let front = node.front_or_poly0 as usize;
            let back = node.back_or_poly_count as usize;
            if front >= nodes.len() || back >= nodes.len() || front == back {
                return Err(W3dError::InvalidAabTree);
            }
            parent_counts[front] = parent_counts[front].saturating_add(1);
            parent_counts[back] = parent_counts[back].saturating_add(1);
        }
    }
    if leaf_coverage.iter().any(|covered| !covered)
        || (!nodes.is_empty() && parent_counts[0] != 0)
        || parent_counts.iter().skip(1).any(|count| *count != 1)
    {
        return Err(W3dError::InvalidAabTree);
    }
    Ok(())
}

fn validate_tree_reachability(nodes: &[W3dAabTreeNode]) -> Result<(), W3dError> {
    if nodes.is_empty() {
        return Ok(());
    }
    let mut state = vec![0_u8; nodes.len()];
    let mut stack = vec![(0_usize, false)];
    while let Some((index, leaving)) = stack.pop() {
        if leaving {
            state[index] = 2;
            continue;
        }
        if state[index] == 1 {
            return Err(W3dError::InvalidAabTree);
        }
        if state[index] == 2 {
            continue;
        }
        state[index] = 1;
        stack.push((index, true));
        let node = nodes[index];
        if !node.is_leaf() {
            stack.push((node.back_or_poly_count as usize, false));
            stack.push((node.front_or_poly0 as usize, false));
        }
    }
    if state.iter().any(|value| *value != 2) {
        return Err(W3dError::InvalidAabTree);
    }
    Ok(())
}

pub(super) fn decode_aab_tree(
    root: &W3dChunk,
    triangle_count: usize,
) -> Result<W3dAabTree, W3dError> {
    let (node_count, polygon_count) = decode_header(root, triangle_count)?;
    let polygon_indices = decode_polygon_indices(root, polygon_count, triangle_count)?;
    let nodes = decode_nodes(root, node_count)?;

    if polygon_count != 0 && nodes.is_empty() {
        return Err(W3dError::InvalidAabTree);
    }
    validate_polygon_coverage(&polygon_indices, triangle_count)?;
    validate_node_graph(&nodes, &polygon_indices)?;
    validate_tree_reachability(&nodes)?;

    Ok(W3dAabTree {
        node_count,
        polygon_count,
        polygon_indices,
        nodes,
    })
}
