//! W3D hierarchy, classic animation, and compressed animation decoder.

use crate::{W3dChunk, W3dError};

use super::{
    common::{child, ensure, f32_at, invalid_array, name, u16_at, u32_at, vec3},
    W3dAnimation, W3dAnimationChannel, W3dBitChannel, W3dCompressedAnimation,
    W3dCompressedBitChannel, W3dCompressedChannel, W3dHierarchy, W3dPivot,
    MAX_ANIMATION_SAMPLES,
};

pub(super) fn decode_hierarchy(root: &W3dChunk) -> Result<W3dHierarchy, W3dError> {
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
    Ok(W3dHierarchy {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        pivot_count,
        center: vec3(data, 24),
        pivots,
    })
}

pub(super) fn decode_classic_channels(root: &W3dChunk) -> Result<Vec<W3dAnimationChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root.children.iter().filter(|c| c.header.chunk_type == 0x202) {
        let data = channel.data.as_slice();
        ensure(data, 16, root.header.chunk_type, 0x202)?;
        let first = u16_at(data, 0);
        let last = u16_at(data, 2);
        let vector_len = u16_at(data, 4);
        if last < first || vector_len == 0 || vector_len > 4 {
            return Err(invalid_array(root.header.chunk_type, 0x202, 4, data.len()));
        }
        let frames = usize::from(last - first) + 1;
        let count = frames.checked_mul(usize::from(vector_len))
            .filter(|count| *count <= MAX_ANIMATION_SAMPLES)
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x202, 4, data.len()))?;
        let expected = 12usize.checked_add(count.checked_mul(4).unwrap_or(usize::MAX))
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x202, 4, data.len()))?;
        if data.len() < expected { return Err(invalid_array(root.header.chunk_type, 0x202, expected, data.len())); }
        let mut values = Vec::with_capacity(frames);
        for frame in 0..frames {
            values.push((0..usize::from(vector_len))
                .map(|component| f32_at(data, 12 + (frame * usize::from(vector_len) + component) * 4))
                .collect());
        }
        result.push(W3dAnimationChannel {
            first_frame: first, last_frame: last, vector_len, flags: u16_at(data, 6),
            pivot: u16_at(data, 8), values,
        });
    }
    Ok(result)
}

pub(super) fn decode_time_coded_channel(data: &[u8], parent: u32) -> Result<W3dCompressedChannel, W3dError> {
    ensure(data, 8, parent, 0x282)?;
    let count = usize::try_from(u32_at(data, 0))
        .map_err(|_| invalid_array(parent, 0x282, 4, data.len()))?;
    let vector_len = usize::from(data[6]);
    if vector_len == 0 || vector_len > 4
        || count.checked_mul(vector_len).filter(|n| *n <= MAX_ANIMATION_SAMPLES).is_none()
    {
        return Err(invalid_array(parent, 0x282, 4, data.len()));
    }
    let stride = 4usize.checked_add(vector_len.checked_mul(4).unwrap_or(usize::MAX))
        .ok_or_else(|| invalid_array(parent, 0x282, 4, data.len()))?;
    let expected = 8usize.checked_add(count.checked_mul(stride).unwrap_or(usize::MAX))
        .ok_or_else(|| invalid_array(parent, 0x282, stride, data.len()))?;
    if data.len() < expected { return Err(invalid_array(parent, 0x282, expected, data.len())); }
    let mut values = Vec::with_capacity(count);
    let mut time_codes = Vec::with_capacity(count);
    for key in 0..count {
        let offset = 8 + key * stride;
        time_codes.push(u32_at(data, offset));
        values.push((0..vector_len).map(|i| f32_at(data, offset + 4 + i * 4)).collect());
    }
    Ok(W3dCompressedChannel { pivot: u16_at(data, 4), flags: data[7], values, time_codes })
}

pub(super) fn adaptive_filter(index: u8) -> f32 {
    const BASE: [f32; 16] = [0.00000001,0.0000001,0.000001,0.00001,0.0001,0.001,0.01,0.1,
        1.0,10.0,100.0,1000.0,10000.0,100000.0,1000000.0,10000000.0];
    if usize::from(index) < BASE.len() { BASE[usize::from(index)] }
    else {
        let ratio = f32::from(index - 16) / 240.0;
        1.0 - libm::sinf(90.0_f32.to_radians() * ratio)
    }
}

pub(super) fn decode_adaptive_delta_channel(data: &[u8], parent: u32) -> Result<W3dCompressedChannel, W3dError> {
    ensure(data, 16, parent, 0x282)?;
    let frame_count = u32_at(data, 0) as usize;
    let pivot = u16_at(data, 4);
    let vector_len = usize::from(data[6]);
    if vector_len == 0 || vector_len > 4 || frame_count == 0
        || frame_count.checked_mul(vector_len).filter(|n| *n <= MAX_ANIMATION_SAMPLES).is_none()
    {
        return Err(invalid_array(parent, 0x282, 4, data.len()));
    }
    let scale = f32_at(data, 8);
    let base_start = 12;
    let base_bytes = vector_len * 4;
    let packet_count = (frame_count - 1).div_ceil(16);
    let packet_bytes = packet_count.checked_mul(vector_len)
        .and_then(|count| count.checked_mul(9))
        .ok_or_else(|| invalid_array(parent, 0x282, 9, data.len()))?;
    let expected = base_start.checked_add(base_bytes)
        .and_then(|size| size.checked_add(packet_bytes))
        .ok_or_else(|| invalid_array(parent, 0x282, 9, data.len()))?;
    if data.len() < expected { return Err(invalid_array(parent, 0x282, expected, data.len())); }
    let mut values = vec![vec![0.0; vector_len]; frame_count];
    for component in 0..vector_len {
        let mut current = f32_at(data, base_start + component * 4);
        values[0][component] = current;
        for frame in 1..frame_count {
            let packet = (frame - 1) / 16;
            let sample = (frame - 1) % 16;
            let offset = base_start + base_bytes + packet * vector_len * 9 + component * 9;
            let packed = data[offset + 1 + sample / 2];
            let nibble = if sample % 2 == 0 { packed & 0x0f } else { packed >> 4 };
            let signed = if nibble & 0x08 != 0 { i16::from(nibble) - 16 } else { i16::from(nibble) };
            current += f32::from(signed) * adaptive_filter(data[offset]) * scale;
            values[frame][component] = current;
        }
    }
    Ok(W3dCompressedChannel { pivot, flags: data[7], values, time_codes: Vec::new() })
}

pub(super) fn decode_compressed_channels(root: &W3dChunk, flavor: u16)
    -> Result<Vec<W3dCompressedChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root.children.iter().filter(|c| c.header.chunk_type == 0x282) {
        result.push(match flavor {
            0 => decode_time_coded_channel(&channel.data, root.header.chunk_type)?,
            1 => decode_adaptive_delta_channel(&channel.data, root.header.chunk_type)?,
            _ => return Err(invalid_array(root.header.chunk_type, 0x282, 1, channel.data.len())),
        });
    }
    Ok(result)
}

pub(super) fn decode_classic_bit_channels(root: &W3dChunk) -> Result<Vec<W3dBitChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root.children.iter().filter(|c| c.header.chunk_type == 0x203) {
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
        let expected = 9usize.checked_add(packed_bytes)
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x203, 1, data.len()))?;
        if data.len() < expected {
            return Err(invalid_array(root.header.chunk_type, 0x203, expected, data.len()));
        }
        let values = (0..frame_count).map(|frame| {
            data[9 + frame / 8] & (1 << (frame % 8)) != 0
        }).collect();
        result.push(W3dBitChannel {
            first_frame: first, last_frame: last, flags: u16_at(data, 4),
            pivot: u16_at(data, 6), default_value: data[8] != 0, values,
        });
    }
    Ok(result)
}

pub(super) fn decode_compressed_bit_channels(root: &W3dChunk)
    -> Result<Vec<W3dCompressedBitChannel>, W3dError> {
    let mut result = Vec::new();
    for channel in root.children.iter().filter(|c| c.header.chunk_type == 0x283) {
        let data = channel.data.as_slice();
        ensure(data, 8, root.header.chunk_type, 0x283)?;
        let count = usize::try_from(u32_at(data, 0))
            .map_err(|_| invalid_array(root.header.chunk_type, 0x283, 4, data.len()))?;
        if count > MAX_ANIMATION_SAMPLES {
            return Err(invalid_array(root.header.chunk_type, 0x283, 4, data.len()));
        }
        let expected = 8usize.checked_add(count.checked_mul(4).unwrap_or(usize::MAX))
            .ok_or_else(|| invalid_array(root.header.chunk_type, 0x283, 4, data.len()))?;
        if data.len() < expected {
            return Err(invalid_array(root.header.chunk_type, 0x283, expected, data.len()));
        }
        let mut time_codes = Vec::with_capacity(count);
        let mut values = Vec::with_capacity(count);
        for index in 0..count {
            let encoded = u32_at(data, 8 + index * 4);
            time_codes.push(encoded & 0x7fff_ffff);
            values.push(encoded & 0x8000_0000 != 0);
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

pub(super) fn decode_animation(root: &W3dChunk) -> Result<W3dAnimation, W3dError> {
    let data = child(root, 0x201)?;
    ensure(data, 44, 0x200, 0x201)?;
    Ok(W3dAnimation {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        hierarchy_name: name(&data[20..36]),
        frame_count: u32_at(data, 36),
        frame_rate: u32_at(data, 40),
        channels: root
            .children
            .iter()
            .filter(|c| matches!(c.header.chunk_type, 0x202 | 0x203))
            .cloned()
            .collect(),
        decoded_channels: decode_classic_channels(root)?,
        decoded_bit_channels: decode_classic_bit_channels(root)?,
    })
}

pub(super) fn decode_compressed_animation(root: &W3dChunk) -> Result<W3dCompressedAnimation, W3dError> {
    let data = child(root, 0x281)?;
    ensure(data, 44, 0x280, 0x281)?;
    Ok(W3dCompressedAnimation {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        hierarchy_name: name(&data[20..36]),
        frame_count: u32_at(data, 36),
        frame_rate: u16_at(data, 40),
        flavor: u16_at(data, 42),
        channels: root
            .children
            .iter()
            .filter(|c| matches!(c.header.chunk_type, 0x282 | 0x283))
            .cloned()
            .collect(),
        decoded_channels: decode_compressed_channels(root, u16_at(data, 42))?,
        decoded_bit_channels: decode_compressed_bit_channels(root)?,
    })
}
