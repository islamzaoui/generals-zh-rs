//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/hanim.cpp`, `hcanim.cpp`,
//! `motchan.cpp` and `w3d_file.h`.
//! W3D hierarchy, classic animation, and compressed animation decoder.

use crate::{W3dChunk, W3dError};

use super::{
    MAX_ANIMATION_SAMPLES, W3dAnimation, W3dAnimationChannel, W3dBitChannel,
    W3dCompressedAnimation, W3dCompressedBitChannel, W3dCompressedChannel, W3dHierarchy, W3dPivot,
    common::{child, ensure, f32_at, invalid_array, name, u16_at, u32_at, vec3},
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
    if let Some(bytes) = super::common::optional_child(root, 0x103) {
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

pub(super) fn decode_classic_channels(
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

pub(super) fn decode_time_coded_channel(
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

pub(super) fn adaptive_filter(index: u8) -> f32 {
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
        1.0 - libm::sinf(90.0_f32.to_radians() * ratio)
    }
}

pub(super) fn decode_adaptive_delta_channel(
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

pub(super) fn decode_compressed_channels(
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

pub(super) fn decode_classic_bit_channels(root: &W3dChunk) -> Result<Vec<W3dBitChannel>, W3dError> {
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

pub(super) fn decode_compressed_bit_channels(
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

pub(super) fn decode_animation(root: &W3dChunk) -> Result<W3dAnimation, W3dError> {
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

pub(super) fn decode_compressed_animation(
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
