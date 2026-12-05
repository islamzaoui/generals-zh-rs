//! Ported from: Core/Libraries/Source/WWVegas/WW3D2/meshgeometry.cpp, meshmdlio.cpp, and `w3d_file.h`.
//! Typed W3D mesh, geometry, and material decoder.

mod geometry;
mod materials;
mod skin;

#[cfg(test)]
mod tests;

use crate::W3dChunk;

use super::{
    W3dMesh, W3dTexture, W3dTriangle,
    common::{
        child, decode_vec3_array, ensure, f32_at, invalid_array, name, optional_child, u16_at,
        u32_at, vec3,
    },
};

use crate::W3dError;

#[allow(clippy::too_many_lines, clippy::cast_possible_truncation)]
pub(super) fn decode_mesh(root: &W3dChunk) -> Result<W3dMesh, W3dError> {
    let data = child(root, 0x1f)?;
    ensure(data, 116, root.header.chunk_type, 0x1f)?;
    let vertex_count = usize::try_from(u32_at(data, 44))
        .map_err(|_| invalid_array(0x000, 0x002, 12, data.len()))?;
    let triangle_count = usize::try_from(u32_at(data, 40))
        .map_err(|_| invalid_array(0x000, 0x020, 32, data.len()))?;

    let vertices = if let Some(bytes) = optional_child(root, 0x002) {
        let decoded = decode_vec3_array(bytes, 0x000, 0x002)?;
        if decoded.len() != vertex_count {
            return Err(invalid_array(0x000, 0x002, 12, bytes.len()));
        }
        decoded
    } else {
        Vec::new()
    };
    let normals = if let Some(bytes) = optional_child(root, 0x003) {
        let decoded = decode_vec3_array(bytes, 0x000, 0x003)?;
        if decoded.len() != vertex_count {
            return Err(invalid_array(0x000, 0x003, 12, bytes.len()));
        }
        decoded
    } else {
        Vec::new()
    };

    let tangents = optional_child(root, 0x060)
        .map(|bytes| decode_vec3_array(bytes, 0x000, 0x060))
        .transpose()?
        .unwrap_or_default();
    if !tangents.is_empty() && tangents.len() != vertex_count {
        return Err(invalid_array(0x000, 0x060, 12, tangents.len() * 12));
    }
    let binormals = optional_child(root, 0x061)
        .map(|bytes| decode_vec3_array(bytes, 0x000, 0x061))
        .transpose()?
        .unwrap_or_default();
    if !binormals.is_empty() && binormals.len() != vertex_count {
        return Err(invalid_array(0x000, 0x061, 12, binormals.len() * 12));
    }
    let vertex_shade_indices = if let Some(bytes) = optional_child(root, 0x022) {
        if bytes.len()
            != vertex_count
                .checked_mul(4)
                .ok_or_else(|| invalid_array(0x000, 0x022, 4, bytes.len()))?
        {
            return Err(invalid_array(0x000, 0x022, 4, bytes.len()));
        }
        bytes
            .chunks_exact(4)
            .map(|entry| u32_at(entry, 0))
            .collect()
    } else {
        Vec::new()
    };
    let user_text = optional_child(root, 0x00c).map(name);

    let triangles = if let Some(bytes) = optional_child(root, 0x020) {
        if bytes.len() % 32 != 0 {
            return Err(invalid_array(0x000, 0x020, 32, bytes.len()));
        }
        let parsed: Vec<W3dTriangle> = bytes
            .chunks_exact(32)
            .map(|entry| W3dTriangle {
                vertex_indices: [u32_at(entry, 0), u32_at(entry, 4), u32_at(entry, 8)],
                attributes: u32_at(entry, 12),
                normal: vec3(entry, 16),
                distance: f32_at(entry, 28),
            })
            .collect();
        for (triangle_index, triangle) in parsed.iter().enumerate() {
            for index in triangle.vertex_indices {
                if index as usize >= vertex_count {
                    return Err(W3dError::InvalidVertexIndex {
                        triangle: triangle_index,
                        index,
                        vertex_count: vertex_count as u32,
                    });
                }
            }
        }
        if parsed.len() != triangle_count {
            return Err(invalid_array(0x000, 0x020, 32, bytes.len()));
        }
        parsed
    } else {
        Vec::new()
    };

    let skin_influences = skin::decode_skin(root, vertex_count)?;

    let aab_tree = root
        .children
        .iter()
        .find(|c| c.header.chunk_type == 0x090)
        .map(|tree| super::collision::decode_aab_tree(tree, triangle_count))
        .transpose()?;
    let material_info = materials::decode_material_info(root)?;
    let shaders = materials::decode_shaders(root)?;
    let fx_shaders = materials::decode_fx_shaders(root)?;
    let vertex_materials = materials::decode_vertex_materials(root)?;

    let mut textures = Vec::new();
    if let Some(table) = root.children.iter().find(|c| c.header.chunk_type == 0x030) {
        for texture in table
            .children
            .iter()
            .filter(|c| c.header.chunk_type == 0x031)
        {
            let texture_name = texture
                .children
                .iter()
                .find(|c| c.header.chunk_type == 0x032)
                .map(|c| name(&c.data))
                .unwrap_or_default();
            let info = texture
                .children
                .iter()
                .find(|c| c.header.chunk_type == 0x033);
            if let Some(info) = info {
                ensure(&info.data, 12, 0x031, 0x033)?;
                textures.push(W3dTexture {
                    name: texture_name,
                    attributes: Some(u16_at(&info.data, 0)),
                    animation_type: Some(u16_at(&info.data, 2)),
                    frame_count: Some(u32_at(&info.data, 4)),
                    frame_rate: Some(f32_at(&info.data, 8)),
                });
            } else {
                textures.push(W3dTexture {
                    name: texture_name,
                    attributes: None,
                    animation_type: None,
                    frame_count: None,
                    frame_rate: None,
                });
            }
        }
    }

    let mut material_passes = Vec::new();
    for pass in root
        .children
        .iter()
        .filter(|c| c.header.chunk_type == 0x038)
    {
        material_passes.push(materials::decode_material_pass(
            pass,
            vertex_count,
            triangle_count,
            vertex_materials.len(),
            shaders.len(),
            textures.len(),
            fx_shaders.len(),
        )?);
    }
    if let Some(info) = material_info {
        if material_passes.len() != info.pass_count as usize
            || vertex_materials.len() != info.vertex_material_count as usize
            || shaders.len() != info.shader_count as usize
            || textures.len() != info.texture_count as usize
        {
            return Err(W3dError::InvalidMaterialInventory);
        }
    }

    let vertex_material_names = vertex_materials
        .iter()
        .map(|material| material.name.clone())
        .collect();
    let first_pass = material_passes.first();
    let first_stage = first_pass.and_then(|pass| pass.texture_stages.first());
    let texcoords = first_stage.map_or_else(Vec::new, |stage| stage.texcoords.clone());
    let triangle_texcoord_indices =
        first_stage.map_or_else(Vec::new, |stage| stage.triangle_texcoord_indices.clone());
    let vertex_colors = first_pass.map_or_else(Vec::new, |pass| pass.diffuse_colors.clone());

    Ok(W3dMesh {
        version: u32_at(data, 0),
        attributes: u32_at(data, 4),
        name: name(&data[8..24]),
        container_name: name(&data[24..40]),
        triangle_count: triangle_count as u32,
        vertex_count: vertex_count as u32,
        material_count: u32_at(data, 48),
        damage_stage_count: u32_at(data, 52),
        sort_level: i32::from_le_bytes(data[56..60].try_into().expect("validated header")),
        prelit_version: u32_at(data, 60),
        vertex_channels: u32_at(data, 68),
        face_channels: u32_at(data, 72),
        bounds_min: vec3(data, 76),
        bounds_max: vec3(data, 88),
        sphere_center: vec3(data, 100),
        sphere_radius: f32_at(data, 112),
        vertices,
        normals,
        tangents,
        binormals,
        vertex_shade_indices,
        user_text,
        triangles,
        texcoords,
        triangle_texcoord_indices,
        vertex_colors,
        skin_influences,
        aab_tree,
        material_info,
        shaders,
        fx_shaders,
        vertex_materials,
        material_passes,
        textures,
        vertex_material_names,
        chunks: root.children.clone(),
    })
}
