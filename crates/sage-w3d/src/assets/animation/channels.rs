//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/hanim.cpp` and `w3d_file.h`.
//! W3D classic (uncompressed) animation channel decoders.

use crate::{W3dChunk, W3dError};

use super::super::{
    MAX_ANIMATION_SAMPLES, W3dAnimation, W3dAnimationChannel, W3dBitChannel,
    common::{child, ensure, f32_at, invalid_array, name, u16_at, u32_at},
};
pub(in crate::assets) fn decode_classic_channels(
    root: &W3dChunk,
) -> Result<Vec<W3dAnimationChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root
        .children
        .iter()
        .filter(|c| c.header.chunk_type == 0x202)
    {
        let data = channel.data.as_slice();
        ensure(data, 16, root.header.chunk_type, 0x202)?;
        let first = u16_at(data, 0);
        let last = u16_at(data, 2);
        let vector_len = u16_at(data, 4);
        let channel_type = u16_at(data, 6);
        let expected_vector_len = if channel_type == 6 { 4 } else { 1 };
        if last < first || channel_type > 6 || vector_len != expected_vector_len {
            return Err(invalid_array(root.header.chunk_type, 0x202, 4, data.len()));
        }
        let frames = usize::from(last - first) + 1;
        let count = frames
            .checked_mul(usize::from(vector_len))
            .filter(|count| *count <= MAX_ANIMATION_SAMPLES)
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x202, 4, data.len()))?;
        let expected = 12usize
            .checked_add(count.saturating_mul(4))
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x202, 4, data.len()))?;
        if data.len() < expected {
            return Err(invalid_array(
                root.header.chunk_type,
                0x202,
                expected,
                data.len(),
            ));
        }
        let mut values = Vec::with_capacity(frames);
        for frame in 0..frames {
            values.push(
                (0..usize::from(vector_len))
                    .map(|component| {
                        f32_at(data, 12 + (frame * usize::from(vector_len) + component) * 4)
                    })
                    .collect(),
            );
        }
        result.push(W3dAnimationChannel {
            first_frame: first,
            last_frame: last,
            vector_len,
            flags: u16_at(data, 6),
            pivot: u16_at(data, 8),
            values,
        });
    }
    Ok(result)
}

pub(in crate::assets) fn decode_classic_bit_channels(
    root: &W3dChunk,
) -> Result<Vec<W3dBitChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root
        .children
        .iter()
        .filter(|c| c.header.chunk_type == 0x203)
    {
        let data = channel.data.as_slice();
        ensure(data, 10, root.header.chunk_type, 0x203)?;
        let first = u16_at(data, 0);
        let last = u16_at(data, 2);
        if last < first {
            return Err(invalid_array(root.header.chunk_type, 0x203, 1, data.len()));
        }
        let frame_count = usize::from(last - first) + 1;
        if frame_count > MAX_ANIMATION_SAMPLES {
            return Err(invalid_array(root.header.chunk_type, 0x203, 1, data.len()));
        }
        let packed_bytes = frame_count.div_ceil(8);
        let expected = 9usize
            .checked_add(packed_bytes)
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x203, 1, data.len()))?;
        if data.len() < expected {
            return Err(invalid_array(
                root.header.chunk_type,
                0x203,
                expected,
                data.len(),
            ));
        }
        let values = (0..frame_count)
            .map(|frame| data[9 + frame / 8] & (1 << (frame % 8)) != 0)
            .collect();
        result.push(W3dBitChannel {
            first_frame: first,
            last_frame: last,
            flags: u16_at(data, 4),
            pivot: u16_at(data, 6),
            default_value: data[8] != 0,
            values,
        });
    }
    Ok(result)
}

pub(in crate::assets) fn decode_animation(root: &W3dChunk) -> Result<W3dAnimation, W3dError> {
    let data = child(root, 0x201)?;
    ensure(data, 44, 0x200, 0x201)?;
    let frame_count = u32_at(data, 36);
    let decoded_channels = decode_classic_channels(root)?;
    let decoded_bit_channels = decode_classic_bit_channels(root)?;
    if decoded_channels
        .iter()
        .any(|channel| u32::from(channel.last_frame) >= frame_count)
        || decoded_bit_channels
            .iter()
            .any(|channel| u32::from(channel.last_frame) >= frame_count)
    {
        return Err(W3dError::InvalidAnimationChannel);
    }
    Ok(W3dAnimation {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        hierarchy_name: name(&data[20..36]),
        frame_count,
        frame_rate: u32_at(data, 40),
        channels: root
            .children
            .iter()
            .filter(|c| matches!(c.header.chunk_type, 0x202 | 0x203))
            .cloned()
            .collect(),
        decoded_channels,
        decoded_bit_channels,
        chunks: root.children.clone(),
    })
}
