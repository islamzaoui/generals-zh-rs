//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/w3d_file.h` binary record layouts.
//! Shared bounded binary reader helpers for W3D chunk decoders.

use super::W3dVertex;
use crate::{W3dChunk, W3dError};

pub(super) fn child(root: &W3dChunk, kind: u32) -> Result<&[u8], W3dError> {
    root.children
        .iter()
        .find(|chunk| chunk.header.chunk_type == kind)
        .map(|chunk| chunk.data.as_slice())
        .ok_or(W3dError::MissingRequiredChunk {
            parent: root.header.chunk_type,
            child: kind,
        })
}

pub(super) fn optional_child(root: &W3dChunk, kind: u32) -> Option<&[u8]> {
    root.children
        .iter()
        .find(|chunk| chunk.header.chunk_type == kind)
        .map(|chunk| chunk.data.as_slice())
}

pub(super) fn invalid_array(
    parent: u32,
    child: u32,
    element_size: usize,
    actual: usize,
) -> W3dError {
    W3dError::InvalidArraySize {
        parent,
        child,
        element_size,
        actual,
    }
}

pub(super) fn decode_vec3_array(
    data: &[u8],
    parent: u32,
    child: u32,
) -> Result<Vec<W3dVertex>, W3dError> {
    if data.len() % 12 != 0 {
        return Err(invalid_array(parent, child, 12, data.len()));
    }
    Ok(data
        .chunks_exact(12)
        .map(|entry| W3dVertex {
            value: vec3(entry, 0),
        })
        .collect())
}

pub(super) fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(
        data[offset..offset + 4]
            .try_into()
            .expect("validated header"),
    )
}
pub(super) fn u16_at(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(
        data[offset..offset + 2]
            .try_into()
            .expect("validated header"),
    )
}
pub(super) fn f32_at(data: &[u8], offset: usize) -> f32 {
    f32::from_bits(u32_at(data, offset))
}
pub(super) fn vec3(data: &[u8], offset: usize) -> [f32; 3] {
    [
        f32_at(data, offset),
        f32_at(data, offset + 4),
        f32_at(data, offset + 8),
    ]
}
pub(super) fn name(data: &[u8]) -> String {
    let end = data
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(data.len());
    String::from_utf8_lossy(&data[..end]).into_owned()
}
pub(super) fn ensure(
    data: &[u8],
    expected: usize,
    parent: u32,
    child: u32,
) -> Result<(), W3dError> {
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
