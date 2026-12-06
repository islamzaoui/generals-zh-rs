//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/hcanim.cpp` and `w3d_file.h`.
//! W3D compressed animation channel decoders.

use crate::{W3dChunk, W3dError};

use super::super::{
    MAX_ANIMATION_SAMPLES, W3dCompressedAnimation, W3dCompressedBitChannel, W3dCompressedChannel,
    common::{child, ensure, f32_at, invalid_array, name, u16_at, u32_at},
};
pub(in crate::assets) fn decode_time_coded_channel(
    data: &[u8],
    parent: u32,
) -> Result<W3dCompressedChannel, W3dError> {
    ensure(data, 8, parent, 0x282)?;
    let count = usize::try_from(u32_at(data, 0))
        .map_err(|_| invalid_array(parent, 0x282, 4, data.len()))?;
    let vector_len = usize::from(data[6]);
    if count == 0 {
        return Err(invalid_array(parent, 0x282, 1, data.len()));
    }
    if vector_len == 0
        || vector_len > 4
        || count
            .checked_mul(vector_len)
            .is_none_or(|n| n > MAX_ANIMATION_SAMPLES)
    {
        return Err(invalid_array(parent, 0x282, 4, data.len()));
    }
    let stride = 4usize
        .checked_add(vector_len.saturating_mul(4))
        .ok_or_else(|| invalid_array(parent, 0x282, 4, data.len()))?;
    let expected = 8usize
        .checked_add(count.saturating_mul(stride))
        .ok_or_else(|| invalid_array(parent, 0x282, stride, data.len()))?;
    if data.len() != expected {
        return Err(invalid_array(parent, 0x282, expected, data.len()));
    }
    let mut values = Vec::with_capacity(count);
    let mut time_codes = Vec::with_capacity(count);
    let mut binary_movement = Vec::with_capacity(count);
    for key in 0..count {
        let offset = 8 + key * stride;
        let encoded_time = u32_at(data, offset);
        time_codes.push(encoded_time & 0x7fff_ffff);
        binary_movement.push(encoded_time & 0x8000_0000 != 0);
        values.push(
            (0..vector_len)
                .map(|i| f32_at(data, offset + 4 + i * 4))
                .collect(),
        );
    }
    if time_codes.windows(2).any(|pair| pair[0] > pair[1]) {
        return Err(invalid_array(parent, 0x282, stride, data.len()));
    }
    Ok(W3dCompressedChannel {
        pivot: u16_at(data, 4),
        flags: data[7],
        values,
        time_codes,
        binary_movement,
    })
}

pub(in crate::assets) fn adaptive_filter(index: u8) -> f32 {
    const BASE: [f32; 16] = [
        0.000_000_01,
        0.000_000_1,
        0.000_001,
        0.000_01,
        0.000_1,
        0.001,
        0.01,
        0.1,
        1.0,
        10.0,
        100.0,
        1_000.0,
        10_000.0,
        100_000.0,
        1_000_000.0,
        10_000_000.0,
    ];
    if usize::from(index) < BASE.len() {
        BASE[usize::from(index)]
    } else {
        let ratio = f32::from(index - 16) / 240.0;
        1.0 - sage_math::sin_f32(90.0_f32.to_radians() * ratio)
    }
}

pub(in crate::assets) fn decode_adaptive_delta_channel(
    data: &[u8],
    parent: u32,
) -> Result<W3dCompressedChannel, W3dError> {
    ensure(data, 16, parent, 0x282)?;
    let frame_count = u32_at(data, 0) as usize;
    let pivot = u16_at(data, 4);
    let vector_len = usize::from(data[6]);
    if vector_len == 0
        || vector_len > 4
        || frame_count == 0
        || frame_count
            .checked_mul(vector_len)
            .is_none_or(|n| n > MAX_ANIMATION_SAMPLES)
    {
        return Err(invalid_array(parent, 0x282, 4, data.len()));
    }
    let scale = f32_at(data, 8);
    let base_start: usize = 12;
    let base_bytes = vector_len * 4;
    let packet_count = (frame_count - 1).div_ceil(16);
    let packet_bytes = packet_count
        .checked_mul(vector_len)
        .and_then(|count| count.checked_mul(9))
        .ok_or_else(|| invalid_array(parent, 0x282, 9, data.len()))?;
    let expected = base_start
        .checked_add(base_bytes)
        .and_then(|size| size.checked_add(packet_bytes))
        .ok_or_else(|| invalid_array(parent, 0x282, 9, data.len()))?;
    if data.len() < expected {
        return Err(invalid_array(parent, 0x282, expected, data.len()));
    }
    let mut values = vec![vec![0.0; vector_len]; frame_count];
    for (component, first) in values[0].iter_mut().enumerate() {
        *first = f32_at(data, base_start + component * 4);
    }
    let mut previous = values[0].clone();
    for (frame, row) in values.iter_mut().enumerate().skip(1) {
        let packet = (frame - 1) / 16;
        let sample = (frame - 1) % 16;
        for (component, value) in row.iter_mut().enumerate() {
            let offset = base_start + base_bytes + packet * vector_len * 9 + component * 9;
            let packed_byte = data[offset + 1 + sample / 2];
            let nibble = if sample % 2 == 0 {
                packed_byte & 0x0f
            } else {
                packed_byte >> 4
            };
            let signed = if nibble & 0x08 != 0 {
                i16::from(nibble) - 16
            } else {
                i16::from(nibble)
            };
            previous[component] += f32::from(signed) * adaptive_filter(data[offset]) * scale;
            *value = previous[component];
        }
    }
    Ok(W3dCompressedChannel {
        pivot,
        flags: data[7],
        values,
        time_codes: Vec::new(),
        binary_movement: Vec::new(),
    })
}

pub(in crate::assets) fn decode_compressed_channels(
    root: &W3dChunk,
    flavor: u16,
) -> Result<Vec<W3dCompressedChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root
        .children
        .iter()
        .filter(|c| c.header.chunk_type == 0x282)
    {
        result.push(match flavor {
            0 => decode_time_coded_channel(&channel.data, root.header.chunk_type)?,
            1 => decode_adaptive_delta_channel(&channel.data, root.header.chunk_type)?,
            _ => {
                return Err(invalid_array(
                    root.header.chunk_type,
                    0x282,
                    1,
                    channel.data.len(),
                ));
            }
        });
    }
    Ok(result)
}

pub(in crate::assets) fn decode_compressed_bit_channels(
    root: &W3dChunk,
) -> Result<Vec<W3dCompressedBitChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root
        .children
        .iter()
        .filter(|c| c.header.chunk_type == 0x283)
    {
        let data = channel.data.as_slice();
        ensure(data, 8, root.header.chunk_type, 0x283)?;
        let count = usize::try_from(u32_at(data, 0))
            .map_err(|_| invalid_array(root.header.chunk_type, 0x283, 4, data.len()))?;
        if count == 0 || count > MAX_ANIMATION_SAMPLES {
            return Err(invalid_array(root.header.chunk_type, 0x283, 4, data.len()));
        }
        let expected = 8usize
            .checked_add(count.saturating_mul(4))
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x283, 4, data.len()))?;
        if data.len() != expected {
            return Err(invalid_array(
                root.header.chunk_type,
                0x283,
                expected,
                data.len(),
            ));
        }
        let mut time_codes = Vec::with_capacity(count);
        let mut values = Vec::with_capacity(count);
        for index in 0..count {
            let encoded = u32_at(data, 8 + index * 4);
            time_codes.push(encoded & 0x7fff_ffff);
            values.push(encoded & 0x8000_0000 != 0);
        }
        if time_codes.windows(2).any(|pair| pair[0] > pair[1]) {
            return Err(invalid_array(root.header.chunk_type, 0x283, 4, data.len()));
        }
        result.push(W3dCompressedBitChannel {
            pivot: u16_at(data, 4),
            flags: data[6],
            default_value: data[7] != 0,
            time_codes,
            values,
        });
    }
    Ok(result)
}

pub(in crate::assets) fn decode_compressed_animation(
    root: &W3dChunk,
) -> Result<W3dCompressedAnimation, W3dError> {
    let data = child(root, 0x281)?;
    ensure(data, 44, 0x280, 0x281)?;
    let frame_count = u32_at(data, 36);
    let flavor = u16_at(data, 42);
    let decoded_channels = decode_compressed_channels(root, flavor)?;
    let decoded_bit_channels = decode_compressed_bit_channels(root)?;
    if decoded_channels.iter().any(|channel| {
        channel
            .time_codes
            .last()
            .is_some_and(|time| *time >= frame_count)
            || (channel.time_codes.is_empty() && channel.values.len() > frame_count as usize)
    }) || decoded_bit_channels.iter().any(|channel| {
        channel
            .time_codes
            .last()
            .is_some_and(|time| *time >= frame_count)
    }) {
        return Err(W3dError::InvalidAnimationChannel);
    }
    Ok(W3dCompressedAnimation {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        hierarchy_name: name(&data[20..36]),
        frame_count,
        frame_rate: u16_at(data, 40),
        flavor,
        channels: root
            .children
            .iter()
            .filter(|c| matches!(c.header.chunk_type, 0x282 | 0x283))
            .cloned()
            .collect(),
        decoded_channels,
        decoded_bit_channels,
        chunks: root.children.clone(),
    })
}
