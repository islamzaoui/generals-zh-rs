//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/hmdldef.cpp`, `boxrobj.cpp`,
//! `part_emt.cpp`, `agg_def.cpp` and `w3d_file.h`.
//! W3D HLOD, collision box, and particle emitter decoder.

use crate::{W3dChunk, W3dError};

use super::{
    W3dAggregate, W3dAggregateClassInfo, W3dAggregateSubobject, W3dBox, W3dEmitter,
    W3dEmitterBlurAnimation, W3dEmitterColorKey, W3dEmitterExtraInfo, W3dEmitterFrameAnimation,
    W3dEmitterInfo, W3dEmitterInfoV2, W3dEmitterLineProperties, W3dEmitterProperties,
    W3dEmitterRotation, W3dEmitterScalarKey, W3dEmitterUserData, W3dHlod, W3dHlodLevel,
    W3dHlodSubObject, W3dShader, W3dTextureParams, W3dTextureReplacer, W3dVolumeRandomizer,
    common::{child, ensure, f32_at, invalid_array, name, optional_child, u16_at, u32_at, vec3},
};

fn decode_hlod_subobjects(array: &W3dChunk) -> Result<(f32, Vec<W3dHlodSubObject>), W3dError> {
    let header = child(array, 0x703)?;
    ensure(header, 8, array.header.chunk_type, 0x703)?;
    let count = u32_at(header, 0) as usize;
    let objects: Vec<_> = array
        .children
        .iter()
        .filter(|c| c.header.chunk_type == 0x704)
        .collect();
    if objects.len() != count {
        return Err(W3dError::InvalidHlodArray);
    }
    let mut models = Vec::with_capacity(count);
    for object in objects {
        ensure(&object.data, 36, array.header.chunk_type, 0x704)?;
        models.push(W3dHlodSubObject {
            bone_index: u32_at(&object.data, 0),
            name: name(&object.data[4..36]),
        });
    }
    Ok((f32_at(header, 4), models))
}

pub(super) fn decode_hlod(root: &W3dChunk) -> Result<W3dHlod, W3dError> {
    let header = child(root, 0x701)?;
    ensure(header, 40, 0x700, 0x701)?;
    let lod_count = u32_at(header, 4);
    let arrays: Vec<_> = root
        .children
        .iter()
        .filter(|c| c.header.chunk_type == 0x702)
        .collect();
    if arrays.len() != lod_count as usize {
        return Err(W3dError::InvalidHlodArray);
    }
    let mut lods = Vec::with_capacity(arrays.len());
    for array in arrays {
        let (max_screen_size, models) = decode_hlod_subobjects(array)?;
        lods.push(W3dHlodLevel {
            max_screen_size,
            models,
        });
    }
    let mut aggregates = Vec::new();
    for array in root
        .children
        .iter()
        .filter(|c| c.header.chunk_type == 0x705)
    {
        let (max_screen_size, models) = decode_hlod_subobjects(array)?;
        aggregates.push(W3dHlodLevel {
            max_screen_size,
            models,
        });
    }
    let mut proxies = Vec::new();
    if let Some(proxy_array) = root.children.iter().find(|c| c.header.chunk_type == 0x706) {
        for proxy in proxy_array
            .children
            .iter()
            .filter(|c| c.header.chunk_type == 0x704)
        {
            ensure(&proxy.data, 36, 0x706, 0x704)?;
            proxies.push(W3dHlodSubObject {
                bone_index: u32_at(&proxy.data, 0),
                name: name(&proxy.data[4..36]),
            });
        }
    }
    Ok(W3dHlod {
        version: u32_at(header, 0),
        lod_count,
        name: name(&header[8..24]),
        hierarchy_name: name(&header[24..40]),
        lods,
        aggregates,
        proxies,
        chunks: root.children.clone(),
    })
}

pub(super) fn decode_box(root: &W3dChunk) -> Result<W3dBox, W3dError> {
    // W3dRGBStruct is four bytes (RGB plus pad), followed by two vectors.
    ensure(&root.data, 68, 0x740, 0x740)?;
    Ok(W3dBox {
        version: u32_at(&root.data, 0),
        attributes: u32_at(&root.data, 4),
        name: name(&root.data[8..40]),
        color: [
            f32::from(root.data[40]) / 255.0,
            f32::from(root.data[41]) / 255.0,
            f32::from(root.data[42]) / 255.0,
        ],
        center: vec3(&root.data, 44),
        extent: vec3(&root.data, 56),
        raw_data: root.data.clone(),
    })
}

fn decode_volume_randomizer(data: &[u8], offset: usize) -> W3dVolumeRandomizer {
    W3dVolumeRandomizer {
        class_id: u32_at(data, offset),
        value1: f32_at(data, offset + 4),
        value2: f32_at(data, offset + 8),
        value3: f32_at(data, offset + 12),
        reserved: [
            u32_at(data, offset + 16),
            u32_at(data, offset + 20),
            u32_at(data, offset + 24),
            u32_at(data, offset + 28),
        ],
    }
}

fn decode_shader_record(data: &[u8]) -> Result<W3dShader, W3dError> {
    ensure(data, 16, 0x500, 0x504)?;
    Ok(W3dShader {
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
    })
}

fn decode_emitter_info_v2(data: &[u8]) -> Result<W3dEmitterInfoV2, W3dError> {
    ensure(data, 124, 0x500, 0x504)?;
    let mut reserved = [0; 6];
    for (index, value) in reserved.iter_mut().enumerate() {
        *value = u32_at(data, 100 + index * 4);
    }
    Ok(W3dEmitterInfoV2 {
        burst_size: u32_at(data, 0),
        creation_volume: decode_volume_randomizer(data, 4),
        velocity_randomizer: decode_volume_randomizer(data, 36),
        outward_velocity: f32_at(data, 68),
        inherited_velocity: f32_at(data, 72),
        shader: decode_shader_record(&data[76..92])?,
        render_mode: u32_at(data, 92),
        frame_mode: u32_at(data, 96),
        reserved,
    })
}

fn decode_emitter_properties(data: &[u8]) -> Result<W3dEmitterProperties, W3dError> {
    ensure(data, 40, 0x500, 0x505)?;
    let color_count =
        usize::try_from(u32_at(data, 0)).map_err(|_| W3dError::InvalidEmitterProperties)?;
    let opacity_count =
        usize::try_from(u32_at(data, 4)).map_err(|_| W3dError::InvalidEmitterProperties)?;
    let size_count =
        usize::try_from(u32_at(data, 8)).map_err(|_| W3dError::InvalidEmitterProperties)?;
    let total_keys = color_count
        .checked_add(opacity_count)
        .and_then(|n| n.checked_add(size_count))
        .filter(|n| *n <= 1_048_576)
        .ok_or(W3dError::InvalidEmitterProperties)?;
    let expected = 40usize
        .checked_add(
            total_keys
                .checked_mul(8)
                .ok_or(W3dError::InvalidEmitterProperties)?,
        )
        .ok_or(W3dError::InvalidEmitterProperties)?;
    if data.len() != expected {
        return Err(W3dError::InvalidHeaderSize {
            parent: 0x500,
            child: 0x505,
            expected,
            actual: data.len(),
        });
    }
    let color_random = [data[12], data[13], data[14], data[15]];
    let opacity_random = f32_at(data, 16);
    let size_random = f32_at(data, 20);
    let mut offset = 40;
    let mut color_keys = Vec::with_capacity(color_count);
    for _ in 0..color_count {
        color_keys.push(W3dEmitterColorKey {
            time: f32_at(data, offset),
            color: [
                data[offset + 4],
                data[offset + 5],
                data[offset + 6],
                data[offset + 7],
            ],
        });
        offset += 8;
    }
    let mut opacity_keys = Vec::with_capacity(opacity_count);
    for _ in 0..opacity_count {
        opacity_keys.push(W3dEmitterScalarKey {
            time: f32_at(data, offset),
            value: f32_at(data, offset + 4),
        });
        offset += 8;
    }
    let mut size_keys = Vec::with_capacity(size_count);
    for _ in 0..size_count {
        size_keys.push(W3dEmitterScalarKey {
            time: f32_at(data, offset),
            value: f32_at(data, offset + 4),
        });
        offset += 8;
    }
    let mut reserved = [0; 4];
    for (index, value) in reserved.iter_mut().enumerate() {
        *value = u32_at(data, 24 + index * 4);
    }
    Ok(W3dEmitterProperties {
        color_random,
        opacity_random,
        size_random,
        reserved,
        color_keys,
        opacity_keys,
        size_keys,
    })
}

fn decode_scalar_keyframes(
    data: &[u8],
    parent: u32,
    header_size: usize,
    count_offset: usize,
) -> Result<(f32, Vec<W3dEmitterScalarKey>), W3dError> {
    ensure(data, header_size, parent, parent)?;
    let count = usize::try_from(u32_at(data, count_offset))
        .map_err(|_| W3dError::InvalidEmitterProperties)?;
    if count > 1_048_576 {
        return Err(W3dError::InvalidEmitterProperties);
    }
    let key_bytes = count
        .checked_mul(8)
        .ok_or(W3dError::InvalidEmitterProperties)?;
    let expected = header_size
        .checked_add(key_bytes)
        .ok_or(W3dError::InvalidEmitterProperties)?;
    if data.len() != expected {
        return Err(W3dError::InvalidHeaderSize {
            parent: 0x500,
            child: parent,
            expected,
            actual: data.len(),
        });
    }
    let mut keys = Vec::with_capacity(count);
    for index in 0..count {
        let offset = header_size + index * 8;
        keys.push(W3dEmitterScalarKey {
            time: f32_at(data, offset),
            value: f32_at(data, offset + 4),
        });
    }
    Ok((f32_at(data, count_offset + 4), keys))
}

fn decode_emitter_line_properties(data: &[u8]) -> Result<W3dEmitterLineProperties, W3dError> {
    ensure(data, 64, 0x500, 0x509)?;
    let mut reserved = [0; 9];
    for (index, value) in reserved.iter_mut().enumerate() {
        *value = u32_at(data, 28 + index * 4);
    }
    Ok(W3dEmitterLineProperties {
        flags: u32_at(data, 0),
        subdivision_level: u32_at(data, 4),
        noise_amplitude: f32_at(data, 8),
        merge_abort_factor: f32_at(data, 12),
        texture_tile_factor: f32_at(data, 16),
        u_per_second: f32_at(data, 20),
        v_per_second: f32_at(data, 24),
        reserved,
    })
}

fn decode_emitter_rotation(data: &[u8]) -> Result<W3dEmitterRotation, W3dError> {
    let (random, keys) = decode_scalar_keyframes(data, 0x50a, 16, 0)?;
    Ok(W3dEmitterRotation {
        random,
        orientation_random: f32_at(data, 8),
        keys,
        reserved: u32_at(data, 12),
    })
}

fn decode_emitter_frame(data: &[u8]) -> Result<W3dEmitterFrameAnimation, W3dError> {
    let (random, keys) = decode_scalar_keyframes(data, 0x50b, 16, 0)?;
    Ok(W3dEmitterFrameAnimation {
        random,
        keys,
        reserved: [u32_at(data, 8), u32_at(data, 12)],
    })
}

fn decode_emitter_blur(data: &[u8]) -> Result<W3dEmitterBlurAnimation, W3dError> {
    let (random, keys) = decode_scalar_keyframes(data, 0x50c, 12, 0)?;
    Ok(W3dEmitterBlurAnimation {
        random,
        keys,
        reserved: u32_at(data, 8),
    })
}

pub(super) fn decode_emitter(root: &W3dChunk) -> Result<W3dEmitter, W3dError> {
    let data = child(root, 0x501)?;
    ensure(data, 20, 0x500, 0x501)?;
    let info = optional_child(root, 0x503)
        .map(|bytes| {
            ensure(bytes, 332, 0x500, 0x503)?;
            Ok::<W3dEmitterInfo, W3dError>(W3dEmitterInfo {
                texture_filename: name(&bytes[..260]),
                start_size: f32_at(bytes, 260),
                end_size: f32_at(bytes, 264),
                lifetime: f32_at(bytes, 268),
                emission_rate: f32_at(bytes, 272),
                max_emissions: f32_at(bytes, 276),
                velocity_random: f32_at(bytes, 280),
                position_random: f32_at(bytes, 284),
                fade_time: f32_at(bytes, 288),
                gravity: f32_at(bytes, 292),
                elasticity: f32_at(bytes, 296),
                velocity: vec3(bytes, 300),
                acceleration: vec3(bytes, 312),
                start_color: [bytes[324], bytes[325], bytes[326], bytes[327]],
                end_color: [bytes[328], bytes[329], bytes[330], bytes[331]],
            })
        })
        .transpose()?;
    let info_v2 = optional_child(root, 0x504)
        .map(decode_emitter_info_v2)
        .transpose()?;
    let properties = optional_child(root, 0x505)
        .map(decode_emitter_properties)
        .transpose()?;
    let line_properties = optional_child(root, 0x509)
        .map(decode_emitter_line_properties)
        .transpose()?;
    let rotation = optional_child(root, 0x50a)
        .map(decode_emitter_rotation)
        .transpose()?;
    let frame_animation = optional_child(root, 0x50b)
        .map(decode_emitter_frame)
        .transpose()?;
    let blur_animation = optional_child(root, 0x50c)
        .map(decode_emitter_blur)
        .transpose()?;
    let extra_info = optional_child(root, 0x50d)
        .map(|bytes| {
            ensure(bytes, 40, 0x500, 0x50d)?;
            let mut padding = [0; 9];
            for (index, value) in padding.iter_mut().enumerate() {
                *value = u32_at(bytes, 4 + index * 4);
            }
            Ok::<W3dEmitterExtraInfo, W3dError>(W3dEmitterExtraInfo {
                future_start_time: f32_at(bytes, 0),
                padding,
            })
        })
        .transpose()?;
    let mut user_data = Vec::new();
    for chunk in root
        .children
        .iter()
        .filter(|c| c.header.chunk_type == 0x502)
    {
        ensure(&chunk.data, 8, 0x500, 0x502)?;
        let string_size = usize::try_from(u32_at(&chunk.data, 4))
            .map_err(|_| W3dError::InvalidEmitterProperties)?;
        let expected = 8usize
            .checked_add(string_size)
            .ok_or(W3dError::InvalidEmitterProperties)?;
        if chunk.data.len() != expected {
            return Err(W3dError::InvalidHeaderSize {
                parent: 0x500,
                child: 0x502,
                expected,
                actual: chunk.data.len(),
            });
        }
        let string_parameter_bytes = chunk.data[8..].to_vec();
        user_data.push(W3dEmitterUserData {
            kind: u32_at(&chunk.data, 0),
            string_parameter: String::from_utf8_lossy(&string_parameter_bytes).into_owned(),
            string_parameter_bytes,
        });
    }
    Ok(W3dEmitter {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        info,
        info_v2,
        properties,
        extra_info,
        user_data,
        line_properties,
        rotation,
        frame_animation,
        blur_animation,
        chunks: root.children.clone(),
    })
}

/// Decodes an aggregate (`agg_def.cpp` `AggregateDefClass::Load_W3D`).
/// Sub-objects are trailing 64-byte records inside the info chunk after
/// `W3dAggregateInfoStruct`, not sub-chunks (see `Read_Info`/`Read_Subobject`).
pub(super) fn decode_aggregate(root: &W3dChunk) -> Result<W3dAggregate, W3dError> {
    let header = child(root, 0x601)?;
    ensure(header, 20, 0x600, 0x601)?;
    let info = child(root, 0x602)?;
    ensure(info, 36, 0x600, 0x602)?;
    let subobject_count = u32_at(info, 32) as usize;
    if subobject_count > 1_048_576 {
        return Err(invalid_array(0x600, 0x602, 64, info.len()));
    }
    let expected = 36usize
        .checked_add(subobject_count.saturating_mul(64))
        .ok_or_else(|| invalid_array(0x600, 0x602, 64, info.len()))?;
    if info.len() != expected {
        return Err(invalid_array(0x600, 0x602, 64, info.len()));
    }
    let subobjects = (0..subobject_count)
        .map(|index| {
            let offset = 36 + index * 64;
            W3dAggregateSubobject {
                name: name(&info[offset..offset + 32]),
                bone_name: name(&info[offset + 32..offset + 64]),
            }
        })
        .collect();

    // Texture replacers: upstream marks this chunk obsolete and only reads
    // the count, but the records (w3d_file.h W3dTextureReplacerStruct) are
    // fixed-size and decoded here when the payload tiles exactly.
    let mut texture_replacers = Vec::new();
    if let Some(data) = optional_child(root, 0x603) {
        ensure(data, 4, 0x600, 0x603)?;
        let count = u32_at(data, 0) as usize;
        let record_len = 15 * 32 + 15 * 32 + 260 + 260 + 12;
        let expected = 4usize
            .checked_add(count.saturating_mul(record_len))
            .ok_or_else(|| invalid_array(0x600, 0x603, record_len, data.len()))?;
        if count > 1_048_576 || data.len() != expected {
            return Err(invalid_array(0x600, 0x603, record_len, data.len()));
        }
        for index in 0..count {
            let base = 4 + index * record_len;
            let entries = |offset: usize| {
                (0..15)
                    .map(|slot| {
                        name(&data[base + offset + slot * 32..base + offset + (slot + 1) * 32])
                    })
                    .collect()
            };
            let params = base + 15 * 32 * 2 + 260 + 260;
            texture_replacers.push(W3dTextureReplacer {
                mesh_path: entries(0),
                bone_path: entries(15 * 32),
                old_texture_name: name(&data[base + 960..base + 960 + 260]),
                new_texture_name: name(&data[base + 1220..base + 1220 + 260]),
                texture_params: W3dTextureParams {
                    attributes: u16_at(data, params),
                    animation_type: u16_at(data, params + 2),
                    frame_count: u32_at(data, params + 4),
                    frame_rate: f32_at(data, params + 8),
                },
            });
        }
    }

    let class_info = optional_child(root, 0x604)
        .map(|data| {
            ensure(data, 20, 0x600, 0x604)?;
            Ok::<W3dAggregateClassInfo, W3dError>(W3dAggregateClassInfo {
                original_class_id: u32_at(data, 0),
                flags: u32_at(data, 4),
                reserved: [u32_at(data, 8), u32_at(data, 12), u32_at(data, 16)],
            })
        })
        .transpose()?;

    Ok(W3dAggregate {
        version: u32_at(header, 0),
        name: name(&header[4..20]),
        base_model_name: name(&info[..32]),
        subobjects,
        texture_replacers,
        class_info,
        chunks: root.children.clone(),
    })
}
