//! W3D HLOD, collision box, and particle emitter decoder.

use crate::{W3dChunk, W3dError};

use super::{
    common::{child, ensure, f32_at, name, optional_child, u32_at, vec3},
    W3dBox, W3dEmitter, W3dEmitterInfo, W3dHlod, W3dHlodLevel, W3dHlodSubObject,
};

fn decode_hlod_subobjects(
    array: &W3dChunk,
) -> Result<(f32, Vec<W3dHlodSubObject>), W3dError> {
    let header = child(array, 0x703)?;
    ensure(header, 8, array.header.chunk_type, 0x703)?;
    let count = u32_at(header, 0) as usize;
    let objects: Vec<_> = array.children.iter().filter(|c| c.header.chunk_type == 0x704).collect();
    if objects.len() != count { return Err(W3dError::InvalidHlodArray); }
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
    let arrays: Vec<_> = root.children.iter().filter(|c| c.header.chunk_type == 0x702).collect();
    if arrays.len() != lod_count as usize { return Err(W3dError::InvalidHlodArray); }
    let mut lods = Vec::with_capacity(arrays.len());
    for array in arrays {
        let (max_screen_size, models) = decode_hlod_subobjects(array)?;
        lods.push(W3dHlodLevel { max_screen_size, models });
    }
    let mut proxies = Vec::new();
    if let Some(proxy_array) = root.children.iter().find(|c| c.header.chunk_type == 0x706) {
        for proxy in proxy_array.children.iter().filter(|c| c.header.chunk_type == 0x704) {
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
    })
}

pub(super) fn decode_emitter(root: &W3dChunk) -> Result<W3dEmitter, W3dError> {
    let data = child(root, 0x501)?;
    ensure(data, 20, 0x500, 0x501)?;
    let info = optional_child(root, 0x503).map(|bytes| {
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
    }).transpose()?;
    Ok(W3dEmitter {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        info,
        info_v2: optional_child(root, 0x504).map(ToOwned::to_owned),
        chunks: root.children.clone(),
    })
}
