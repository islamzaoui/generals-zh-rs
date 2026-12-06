//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/sphereobj.cpp`,
//! `ringobj.cpp`, `prim_anim.h` and `Core/Libraries/Source/WWVegas/WWLib/chunkio.h` (micro-chunks).
//! W3D procedural sphere and ring decoder.
//!
//! Format (both objects): the root chunk wraps a definition sub-chunk
//! (id 1) followed by channel sub-chunks (ids 2-5). Each channel wraps one
//! `CHUNKID_VARIABLES` chunk (`0x03150809`, `prim_anim.h`) whose payload is
//! a stream of micro-chunks (`[id u8][size u8][payload]`, `chunkio.h`);
//! micro-chunk id 1 (`VARID_KEY`) carries one `KeyClass<T>` record:
//! the value followed by its time (`prim_anim.h` lines 71-91).

use crate::{W3dChunk, W3dError};

use super::{
    W3dAlphaVector, W3dAlphaVectorKey, W3dEmitterScalarKey, W3dRing, W3dSphere, W3dVec2Key,
    W3dVectorKey,
    common::{child, ensure, f32_at, invalid_array, name, shader_record, u32_at, vec3},
};

const CHANNEL_VARIABLES_CHUNK: u32 = 0x0315_0809;
const MICRO_KEY_ID: u8 = 1;
const MAX_KEYS: usize = 1_048_576;

/// Returns the key records of one primitive-animation channel, or an empty
/// vector when the channel chunk is absent.
fn channel_records(
    root: &W3dChunk,
    channel_id: u32,
    record_len: usize,
) -> Result<Vec<Vec<u8>>, W3dError> {
    let Some(channel) = root
        .children
        .iter()
        .find(|chunk| chunk.header.chunk_type == channel_id)
    else {
        return Ok(Vec::new());
    };
    // Normally the channel's container bit is set and the variables chunk
    // is a parsed child. Handle a bit-clear channel (kept as raw data) by
    // parsing its payload as a chunk region.
    let variables_data: Vec<u8> = if channel.data.is_empty() {
        channel
            .children
            .iter()
            .find(|chunk| chunk.header.chunk_type == CHANNEL_VARIABLES_CHUNK)
            .map_or_else(Vec::new, |chunk| chunk.data.clone())
    } else {
        crate::parse_chunks(&channel.data)?
            .into_iter()
            .find(|chunk| chunk.header.chunk_type == CHANNEL_VARIABLES_CHUNK)
            .map_or_else(Vec::new, |chunk| chunk.data)
    };

    let mut records = Vec::new();
    let mut offset = 0;
    while offset < variables_data.len() {
        if variables_data.len() - offset < 2 {
            return Err(invalid_array(
                root.header.chunk_type,
                channel_id,
                record_len,
                variables_data.len(),
            ));
        }
        let micro_id = variables_data[offset];
        let micro_size = usize::from(variables_data[offset + 1]);
        let payload_start = offset + 2;
        let payload_end = payload_start.checked_add(micro_size).ok_or_else(|| {
            invalid_array(root.header.chunk_type, channel_id, 2, variables_data.len())
        })?;
        if payload_end > variables_data.len() {
            return Err(invalid_array(
                root.header.chunk_type,
                channel_id,
                record_len,
                variables_data.len(),
            ));
        }
        if micro_id == MICRO_KEY_ID {
            if micro_size != record_len || records.len() >= MAX_KEYS {
                return Err(invalid_array(
                    root.header.chunk_type,
                    channel_id,
                    record_len,
                    micro_size,
                ));
            }
            records.push(variables_data[payload_start..payload_end].to_vec());
        }
        offset = payload_end;
    }
    Ok(records)
}

fn vec2_at(data: &[u8], offset: usize) -> [f32; 2] {
    [f32_at(data, offset), f32_at(data, offset + 4)]
}

fn alpha_vector_at(data: &[u8], offset: usize) -> W3dAlphaVector {
    W3dAlphaVector {
        angle: [
            f32_at(data, offset),
            f32_at(data, offset + 4),
            f32_at(data, offset + 8),
            f32_at(data, offset + 12),
        ],
        intensity: f32_at(data, offset + 16),
    }
}

fn vector_keys(root: &W3dChunk, channel_id: u32) -> Result<Vec<W3dVectorKey>, W3dError> {
    Ok(channel_records(root, channel_id, 16)?
        .iter()
        .map(|record| W3dVectorKey {
            value: vec3(record, 0),
            time: f32_at(record, 12),
        })
        .collect())
}

fn scalar_keys(root: &W3dChunk, channel_id: u32) -> Result<Vec<W3dEmitterScalarKey>, W3dError> {
    Ok(channel_records(root, channel_id, 8)?
        .iter()
        .map(|record| W3dEmitterScalarKey {
            value: f32_at(record, 0),
            time: f32_at(record, 4),
        })
        .collect())
}

fn vec2_keys(root: &W3dChunk, channel_id: u32) -> Result<Vec<W3dVec2Key>, W3dError> {
    Ok(channel_records(root, channel_id, 12)?
        .iter()
        .map(|record| W3dVec2Key {
            value: vec2_at(record, 0),
            time: f32_at(record, 8),
        })
        .collect())
}

fn alpha_vector_keys(root: &W3dChunk, channel_id: u32) -> Result<Vec<W3dAlphaVectorKey>, W3dError> {
    Ok(channel_records(root, channel_id, 24)?
        .iter()
        .map(|record| W3dAlphaVectorKey {
            value: alpha_vector_at(record, 0),
            time: f32_at(record, 20),
        })
        .collect())
}

/// Decodes a sphere object (`sphereobj.cpp` `SpherePrototypeClass::Load`).
pub(super) fn decode_sphere(root: &W3dChunk) -> Result<W3dSphere, W3dError> {
    let data = child(root, 1)?;
    ensure(data, 164, 0x741, 1)?;
    Ok(W3dSphere {
        version: u32_at(data, 0),
        attributes: u32_at(data, 4),
        name: name(&data[8..40]),
        center: vec3(data, 40),
        extent: vec3(data, 52),
        anim_duration: f32_at(data, 64),
        default_color: vec3(data, 68),
        default_alpha: f32_at(data, 80),
        default_scale: vec3(data, 84),
        default_vector: alpha_vector_at(data, 96),
        texture_name: name(&data[116..148]),
        shader: shader_record(&data[148..164]),
        color_keys: vector_keys(root, 2)?,
        alpha_keys: scalar_keys(root, 3)?,
        scale_keys: vector_keys(root, 4)?,
        vector_keys: alpha_vector_keys(root, 5)?,
        chunks: root.children.clone(),
    })
}

/// Decodes a ring object (`ringobj.cpp` `RingPrototypeClass::Load`).
pub(super) fn decode_ring(root: &W3dChunk) -> Result<W3dRing, W3dError> {
    let data = child(root, 1)?;
    ensure(data, 168, 0x742, 1)?;
    Ok(W3dRing {
        version: u32_at(data, 0),
        attributes: u32_at(data, 4),
        name: name(&data[8..40]),
        center: vec3(data, 40),
        extent: vec3(data, 52),
        anim_duration: f32_at(data, 64),
        default_color: vec3(data, 68),
        default_alpha: f32_at(data, 80),
        default_inner_scale: vec2_at(data, 84),
        default_outer_scale: vec2_at(data, 92),
        inner_extent: vec2_at(data, 100),
        outer_extent: vec2_at(data, 108),
        texture_name: name(&data[116..148]),
        shader: shader_record(&data[148..164]),
        texture_tile_count: i32::from_le_bytes(
            data[164..168].try_into().expect("validated definition"),
        ),
        color_keys: vector_keys(root, 2)?,
        alpha_keys: scalar_keys(root, 3)?,
        inner_scale_keys: vec2_keys(root, 4)?,
        outer_scale_keys: vec2_keys(root, 5)?,
        chunks: root.children.clone(),
    })
}
