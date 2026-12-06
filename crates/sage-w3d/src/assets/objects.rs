//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/hmdldef.cpp`, `boxrobj.cpp`,
//! `agg_def.cpp`, `collect.cpp`, `snappts.cpp`, `distlod.cpp`, `GeneralsMD`
//! `dazzle.cpp` and `w3d_file.h`.
//! W3D HLOD, collision box, and aggregate decoder.

use crate::{W3dChunk, W3dError};

use super::{
    W3dAggregate, W3dAggregateClassInfo, W3dAggregateSubobject, W3dBox, W3dCollection,
    W3dCollectionPlacedObject, W3dDazzle, W3dHModel, W3dHModelConnection, W3dHlod, W3dHlodLevel,
    W3dHlodSubObject, W3dLod, W3dLodModel, W3dNullObject, W3dTextureParams, W3dTextureReplacer,
    common::{
        child, decode_vec3_array, ensure, f32_at, invalid_array, name, optional_child, u16_at,
        u32_at, vec3,
    },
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

fn decode_placed_object(
    data: &[u8],
    parent: u32,
    child_kind: u32,
) -> Result<W3dCollectionPlacedObject, W3dError> {
    ensure(data, 56, parent, child_kind)?;
    let name_len = u32_at(data, 52) as usize;
    let expected = 56usize
        .checked_add(name_len)
        .ok_or_else(|| invalid_array(parent, child_kind, 1, data.len()))?;
    if data.len() < expected {
        return Err(invalid_array(parent, child_kind, expected, data.len()));
    }
    let mut transform = [[0.0; 3]; 4];
    for (row, values) in transform.iter_mut().enumerate() {
        *values = vec3(data, 4 + row * 12);
    }
    Ok(W3dCollectionPlacedObject {
        version: u32_at(data, 0),
        transform,
        name: name(&data[56..56 + name_len]),
    })
}

/// Decodes a null object (`W3dNullObjectStruct`, 48 bytes).
pub(super) fn decode_null_object(root: &W3dChunk) -> Result<W3dNullObject, W3dError> {
    ensure(&root.data, 48, 0x750, 0x750)?;
    Ok(W3dNullObject {
        version: u32_at(&root.data, 0),
        attributes: u32_at(&root.data, 4),
        pad: [u32_at(&root.data, 8), u32_at(&root.data, 12)],
        name: name(&root.data[16..48]),
    })
}

/// Decodes a dazzle object: name and type-name string chunks
/// (`GeneralsMD` `dazzle.cpp` `DazzlePrototypeClass::Load_W3D`). Missing
/// strings default to empty, as upstream leaves them unset.
pub(super) fn decode_dazzle(root: &W3dChunk) -> W3dDazzle {
    W3dDazzle {
        name: optional_child(root, 0x901).map(name).unwrap_or_default(),
        type_name: optional_child(root, 0x902).map(name).unwrap_or_default(),
        chunks: root.children.clone(),
    }
}

/// Decodes a hierarchy model (`hmdldef.cpp` `HModelDefClass::Load_W3D`).
/// Node, collision-node, and skin-node chunks share one record layout and
/// one ordered connection list upstream.
pub(super) fn decode_hmodel(root: &W3dChunk) -> Result<W3dHModel, W3dError> {
    let header = child(root, 0x301)?;
    ensure(header, 38, 0x300, 0x301)?;
    let version = u32_at(header, 0);
    // Pre-3.0 files gain a root pivot upstream: indices shift by one.
    let pre30 = version < 0x0003_0000;
    let mut connections = Vec::new();
    let mut points = Vec::new();
    for chunk in &root.children {
        match chunk.header.chunk_type {
            0x302..=0x304 => {
                ensure(&chunk.data, 18, 0x300, chunk.header.chunk_type)?;
                let stored = u16_at(&chunk.data, 16);
                let pivot_index = if pre30 {
                    if stored == u16::MAX { 0 } else { stored + 1 }
                } else {
                    stored
                };
                connections.push(W3dHModelConnection {
                    chunk_type: chunk.header.chunk_type,
                    name: name(&chunk.data[..16]),
                    pivot_index,
                });
            }
            0x440 => {
                points = decode_vec3_array(&chunk.data, 0x300, 0x440)?
                    .into_iter()
                    .map(|vertex| vertex.value)
                    .collect();
            }
            _ => {}
        }
    }
    Ok(W3dHModel {
        version,
        name: name(&header[4..20]),
        hierarchy_name: name(&header[20..36]),
        num_connections: u16_at(header, 36),
        connections,
        points,
        chunks: root.children.clone(),
    })
}

/// Decodes an LOD model (`distlod.cpp` `DistLODDefClass::Load_W3D`).
pub(super) fn decode_lod_model(root: &W3dChunk) -> Result<W3dLodModel, W3dError> {
    let header = child(root, 0x401)?;
    ensure(header, 22, 0x400, 0x401)?;
    let mut lods = Vec::new();
    let mut points = Vec::new();
    for chunk in &root.children {
        match chunk.header.chunk_type {
            0x402 => {
                ensure(&chunk.data, 40, 0x400, 0x402)?;
                lods.push(W3dLod {
                    name: name(&chunk.data[..32]),
                    min_distance: f32_at(&chunk.data, 32),
                    max_distance: f32_at(&chunk.data, 36),
                });
            }
            0x440 => {
                points = decode_vec3_array(&chunk.data, 0x400, 0x440)?
                    .into_iter()
                    .map(|vertex| vertex.value)
                    .collect();
            }
            _ => {}
        }
    }
    Ok(W3dLodModel {
        version: u32_at(header, 0),
        name: name(&header[4..20]),
        num_lods: u16_at(header, 20),
        lods,
        points,
        chunks: root.children.clone(),
    })
}

/// Decodes a snap-points leaf (`snappts.cpp` `SnapPointsClass::Load_W3D`):
/// a bare array of `W3dVectorStruct`s with no header.
pub(super) fn decode_points(root: &W3dChunk) -> Result<Vec<[f32; 3]>, W3dError> {
    Ok(decode_vec3_array(&root.data, 0x440, 0x440)?
        .into_iter()
        .map(|vertex| vertex.value)
        .collect())
}

/// Decodes a collection (`collect.cpp` `CollectionDefClass::Load`).
pub(super) fn decode_collection(root: &W3dChunk) -> Result<W3dCollection, W3dError> {
    let header = child(root, 0x421)?;
    ensure(header, 32, 0x420, 0x421)?;
    let mut object_names = Vec::new();
    let mut placeholders = Vec::new();
    let mut transforms = Vec::new();
    let mut points = Vec::new();
    for chunk in &root.children {
        match chunk.header.chunk_type {
            0x422 => object_names.push(name(&chunk.data)),
            0x423 => placeholders.push(decode_placed_object(&chunk.data, 0x420, 0x423)?),
            0x424 => transforms.push(decode_placed_object(&chunk.data, 0x420, 0x424)?),
            0x440 => {
                points = decode_vec3_array(&chunk.data, 0x420, 0x440)?
                    .into_iter()
                    .map(|vertex| vertex.value)
                    .collect();
            }
            _ => {}
        }
    }
    Ok(W3dCollection {
        version: u32_at(header, 0),
        name: name(&header[4..20]),
        render_object_count: u32_at(header, 20),
        object_names,
        placeholders,
        transforms,
        points,
        chunks: root.children.clone(),
    })
}
