//! Typed W3D mesh, geometry, and material decoder.

use crate::{W3dChunk, W3dError};

use super::{
    common::{child, decode_vec3_array, ensure, f32_at, invalid_array, name, optional_child, u16_at, u32_at, vec3},
    W3dMesh, W3dSkinInfluence, W3dTexture, W3dTriangle,
};

pub(super) fn decode_mesh(root: &W3dChunk) -> Result<W3dMesh, W3dError> {
    let data = child(root, 0x1f)?;
    ensure(data, 116, root.header.chunk_type, 0x1f)?;
    let vertex_count = u32_at(data, 44);
    let triangle_count = u32_at(data, 40);
    let vertices = if let Some(bytes) = optional_child(root, 0x002) {
        let decoded = decode_vec3_array(bytes, 0x000, 0x002)?;
        if decoded.len() != vertex_count as usize {
            return Err(invalid_array(0x000, 0x002, 12, bytes.len()));
        }
        decoded
    } else {
        Vec::new()
    };
    let normals = if let Some(bytes) = optional_child(root, 0x003) {
        let decoded = decode_vec3_array(bytes, 0x000, 0x003)?;
        if decoded.len() != vertex_count as usize {
            return Err(invalid_array(0x000, 0x003, 12, bytes.len()));
        }
        decoded
    } else {
        Vec::new()
    };
    let triangles = if let Some(bytes) = optional_child(root, 0x020) {
        if bytes.len() % 32 != 0 { return Err(invalid_array(0x000, 0x020, 32, bytes.len())); }
        let parsed: Vec<W3dTriangle> = bytes.chunks_exact(32).map(|entry| W3dTriangle {
            vertex_indices: [u32_at(entry, 0), u32_at(entry, 4), u32_at(entry, 8)],
            attributes: u32_at(entry, 12), normal: vec3(entry, 16), distance: f32_at(entry, 28),
        }).collect();
        for (triangle_index, triangle) in parsed.iter().enumerate() {
            for index in triangle.vertex_indices {
                if index >= vertex_count {
                    return Err(W3dError::InvalidVertexIndex { triangle: triangle_index, index, vertex_count });
                }
            }
        }
        if parsed.len() != triangle_count as usize {
            return Err(invalid_array(0x000, 0x020, 32, bytes.len()));
        }
        parsed
    } else { Vec::new() };
    let skin_influences = if let Some(bytes) = optional_child(root, 0x00e) {
        if bytes.len() % 8 != 0 { return Err(invalid_array(0x000, 0x00e, 8, bytes.len())); }
        let parsed: Vec<_> = bytes.chunks_exact(8)
            .map(|entry| W3dSkinInfluence { bone_index: u16_at(entry, 0) }).collect();
        if parsed.len() != vertex_count as usize {
            return Err(invalid_array(0x000, 0x00e, 8, bytes.len()));
        }
        parsed
    } else { Vec::new() };

    let mut textures = Vec::new();
    if let Some(table) = root.children.iter().find(|c| c.header.chunk_type == 0x030) {
        for texture in table.children.iter().filter(|c| c.header.chunk_type == 0x031) {
            let texture_name = texture.children.iter().find(|c| c.header.chunk_type == 0x032)
                .map(|c| name(&c.data)).unwrap_or_default();
            let info = texture.children.iter().find(|c| c.header.chunk_type == 0x033);
            if let Some(info) = info {
                ensure(&info.data, 12, 0x031, 0x033)?;
                textures.push(W3dTexture {
                    name: texture_name, attributes: Some(u16_at(&info.data, 0)),
                    animation_type: Some(u16_at(&info.data, 2)),
                    frame_count: Some(u32_at(&info.data, 4)),
                    frame_rate: Some(f32_at(&info.data, 8)),
                });
            } else {
                textures.push(W3dTexture { name: texture_name, attributes: None,
                    animation_type: None, frame_count: None, frame_rate: None });
            }
        }
    }
    let mut vertex_material_names = Vec::new();
    if let Some(table) = root.children.iter().find(|c| c.header.chunk_type == 0x02a) {
        for material in table.children.iter().filter(|c| c.header.chunk_type == 0x02b) {
            if let Some(entry) = material.children.iter().find(|c| c.header.chunk_type == 0x02c) {
                vertex_material_names.push(name(&entry.data));
            }
        }
    }

    // Use the first material pass and first texture stage as the base UV set.
    let first_pass = root.children.iter().find(|c| c.header.chunk_type == 0x038);
    let first_stage = first_pass.and_then(|pass| pass.children.iter()
        .find(|c| c.header.chunk_type == 0x048));
    let texcoord_bytes = first_stage.and_then(|stage| stage.children.iter()
        .find(|c| c.header.chunk_type == 0x04a)).map(|chunk| chunk.data.as_slice());
    let texcoords = if let Some(bytes) = texcoord_bytes {
        if bytes.len() % 8 != 0 { return Err(invalid_array(0x000, 0x04a, 8, bytes.len())); }
        bytes.chunks_exact(8).map(|entry| [f32_at(entry, 0), 1.0 - f32_at(entry, 4)]).collect()
    } else { Vec::new() };
    let triangle_texcoord_indices = if let Some(bytes) = first_stage.and_then(|stage| stage.children.iter()
        .find(|c| c.header.chunk_type == 0x04b)).map(|chunk| chunk.data.as_slice()) {
        if bytes.len() % 12 != 0 { return Err(invalid_array(0x000, 0x04b, 12, bytes.len())); }
        let parsed: Vec<[u32; 3]> = bytes.chunks_exact(12)
            .map(|entry| [u32_at(entry, 0), u32_at(entry, 4), u32_at(entry, 8)]).collect();
        if parsed.len() != triangle_count as usize {
            return Err(invalid_array(0x000, 0x04b, 12, bytes.len()));
        }
        for (triangle_index, indices) in parsed.iter().enumerate() {
            for index in indices {
                if *index as usize >= texcoords.len() {
                    return Err(W3dError::InvalidTextureCoordinateIndex {
                        triangle: triangle_index, index: *index, texcoord_count: texcoords.len(),
                    });
                }
            }
        }
        parsed
    } else { Vec::new() };
    let vertex_colors = if let Some(bytes) = first_pass.and_then(|pass| pass.children.iter()
        .find(|c| c.header.chunk_type == 0x03b)).map(|chunk| chunk.data.as_slice()) {
        if bytes.len() != vertex_count as usize * 4 {
            return Err(invalid_array(0x000, 0x03b, 4, bytes.len()));
        }
        bytes.chunks_exact(4).map(|rgba| [rgba[0], rgba[1], rgba[2], rgba[3]]).collect()
    } else { Vec::new() };

    Ok(W3dMesh {
        version: u32_at(data, 0), attributes: u32_at(data, 4),
        name: name(&data[8..24]), container_name: name(&data[24..40]),
        triangle_count, vertex_count, material_count: u32_at(data, 48),
        damage_stage_count: u32_at(data, 52),
        sort_level: i32::from_le_bytes(data[56..60].try_into().expect("validated header")),
        prelit_version: u32_at(data, 60), vertex_channels: u32_at(data, 68),
        face_channels: u32_at(data, 72), bounds_min: vec3(data, 76),
        bounds_max: vec3(data, 88), sphere_center: vec3(data, 100),
        sphere_radius: f32_at(data, 112), vertices, normals, triangles,
        texcoords, triangle_texcoord_indices, vertex_colors, skin_influences,
        textures, vertex_material_names, chunks: root.children.clone(),
    })
}
