//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/w3d_file.h` binary record layouts.
//! Shared bounded binary reader helpers for W3D chunk decoders.

use super::{W3dShader, W3dVertex};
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

/// Length policy shared by the typed decoders, mirroring upstream
/// `ChunkLoadClass::Read` behavior: fixed-size headers require a minimum
/// length and tolerate trailing bytes (upstream reads the struct, then
/// `Close_Chunk` skips the rest); arrays whose element count is declared
/// in a header must match that count exactly; bare arrays with no declared
/// count (snap points) use integer division, dropping a trailing partial
/// record (see `decode_points`).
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

/// Decodes a snap-points payload (`snappts.cpp`): the upstream loader uses
/// integer division for the point count, so a trailing partial record is
/// dropped rather than treated as an error.
pub(super) fn decode_points(data: &[u8]) -> Vec<[f32; 3]> {
    data.chunks_exact(12).map(|entry| vec3(entry, 0)).collect()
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
/// Decodes one 16-byte fixed-function shader record (`W3dShaderStruct`).
/// Callers must have validated at least 16 bytes at `data`.
pub(super) fn shader_record(data: &[u8]) -> W3dShader {
    W3dShader {
        depth_compare: data[0],
        depth_mask: data[1],
        color_mask: data[2],
        destination_blend: data[3],
        fog_function: data[4],
        primary_gradient: data[5],
        secondary_gradient: data[6],
        source_blend: data[7],
        texturing: data[8],
        detail_color_function: data[9],
        detail_alpha_function: data[10],
        shader_preset: data[11],
        alpha_test: data[12],
        post_detail_color_function: data[13],
        post_detail_alpha_function: data[14],
        reserved: data[15],
    }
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
