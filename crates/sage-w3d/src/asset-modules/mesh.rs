//! Ported from: Core/Libraries/Source/WWVegas/WW3D2/meshgeometry.cpp, meshmdlio.cpp, and w3d_file.h.
//! Typed W3D mesh, geometry, and material decoder.

use crate::{W3dChunk, W3dError};

use super::{
    W3dAabTree, W3dFxShader, W3dMaterialInfo, W3dMaterialPass, W3dMesh, W3dShader,
    W3dSkinInfluence, W3dTexture, W3dTextureStage, W3dTriangle, W3dVertexMaterial,
    W3dVertexMaterialInfo,
    common::{
        child, decode_vec3_array, ensure, f32_at, invalid_array, name, optional_child, u16_at,
        u32_at, vec3,
    },
};

fn decode_indices(
    parent: u32,
    chunk_type: u32,
    data: &[u8],
    expected_count: usize,
) -> Result<Vec<u32>, W3dError> {
    if data.len() % 4 != 0 {
        return Err(invalid_array(parent, chunk_type, 4, data.len()));
    }
    let values: Vec<u32> = data.chunks_exact(4).map(|entry| u32_at(entry, 0)).collect();
    if (expected_count == 0 && !values.is_empty())
        || (expected_count != 0 && values.len() != 1 && values.len() != expected_count)
    {
        return Err(invalid_array(parent, chunk_type, 4, data.len()));
    }
    Ok(values)
}

fn decode_rgba(
    parent: u32,
    chunk_type: u32,
    data: &[u8],
    count: usize,
) -> Result<Vec<[u8; 4]>, W3dError> {
    let expected = count
        .checked_mul(4)
        .ok_or_else(|| invalid_array(parent, chunk_type, 4, data.len()))?;
    if data.len() != expected {
        return Err(invalid_array(parent, chunk_type, 4, data.len()));
    }
    Ok(data
        .chunks_exact(4)
        .map(|p| [p[0], p[1], p[2], p[3]])
        .collect())
}

fn decode_rgb(
    parent: u32,
    chunk_type: u32,
    data: &[u8],
    count: usize,
) -> Result<Vec<[u8; 3]>, W3dError> {
    let expected = count
        .checked_mul(4)
        .ok_or_else(|| invalid_array(parent, chunk_type, 4, data.len()))?;
    if data.len() != expected {
        return Err(invalid_array(parent, chunk_type, 4, data.len()));
    }
    Ok(data.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect())
}

fn decode_shaders(root: &W3dChunk) -> Result<Vec<W3dShader>, W3dError> {
    let Some(bytes) = optional_child(root, 0x029) else {
        return Ok(Vec::new());
    };
    if bytes.len() % 16 != 0 {
        return Err(invalid_array(
            root.header.chunk_type,
            0x029,
            16,
            bytes.len(),
        ));
    }
    Ok(bytes
        .chunks_exact(16)
        .map(|p| W3dShader {
            depth_compare: p[0],
            depth_mask: p[1],
            color_mask: p[2],
            destination_blend: p[3],
            fog_function: p[4],
            primary_gradient: p[5],
            secondary_gradient: p[6],
            source_blend: p[7],
            texturing: p[8],
            detail_color_function: p[9],
            detail_alpha_function: p[10],
            shader_preset: p[11],
            alpha_test: p[12],
            post_detail_color_function: p[13],
            post_detail_alpha_function: p[14],
            reserved: p[15],
        })
        .collect())
}

fn decode_vertex_materials(root: &W3dChunk) -> Result<Vec<W3dVertexMaterial>, W3dError> {
    let Some(table) = root.children.iter().find(|c| c.header.chunk_type == 0x02a) else {
        return Ok(Vec::new());
    };
    let mut result = Vec::new();
    for material in table
        .children
        .iter()
        .filter(|c| c.header.chunk_type == 0x02b)
    {
        let material_name = material
            .children
            .iter()
            .find(|c| c.header.chunk_type == 0x02c)
            .map(|chunk| name(&chunk.data))
            .unwrap_or_default();
        let info = material
            .children
            .iter()
            .find(|c| c.header.chunk_type == 0x02d)
            .map(|chunk| {
                ensure(&chunk.data, 32, 0x02b, 0x02d)?;
                Ok::<W3dVertexMaterialInfo, W3dError>(W3dVertexMaterialInfo {
                    attributes: u32_at(&chunk.data, 0),
                    ambient: [chunk.data[4], chunk.data[5], chunk.data[6]],
                    diffuse: [chunk.data[8], chunk.data[9], chunk.data[10]],
                    specular: [chunk.data[12], chunk.data[13], chunk.data[14]],
                    emissive: [chunk.data[16], chunk.data[17], chunk.data[18]],
                    shininess: f32_at(&chunk.data, 20),
                    opacity: f32_at(&chunk.data, 24),
                    translucency: f32_at(&chunk.data, 28),
                })
            })
            .transpose()?;
        let mapper_args0 = material
            .children
            .iter()
            .find(|c| c.header.chunk_type == 0x02e)
            .map(|chunk| name(&chunk.data));
        let mapper_args1 = material
            .children
            .iter()
            .find(|c| c.header.chunk_type == 0x02f)
            .map(|chunk| name(&chunk.data));
        result.push(W3dVertexMaterial {
            name: material_name,
            info,
            mapper_args0,
            mapper_args1,
        });
    }
    Ok(result)
}

fn decode_fx_shaders(root: &W3dChunk) -> Result<Vec<W3dFxShader>, W3dError> {
    let Some(table) = root
        .children
        .iter()
        .find(|chunk| chunk.header.chunk_type == 0x050)
    else {
        return Ok(Vec::new());
    };
    let mut result = Vec::new();
    for shader in table
        .children
        .iter()
        .filter(|chunk| chunk.header.chunk_type == 0x051)
    {
        let info = shader
            .children
            .iter()
            .find(|chunk| chunk.header.chunk_type == 0x052)
            .ok_or(W3dError::MissingRequiredChunk {
                parent: 0x051,
                child: 0x052,
            })?;
        ensure(&info.data, 36, 0x051, 0x052)?;
        let raw_constants = shader
            .children
            .iter()
            .filter(|chunk| chunk.header.chunk_type == 0x053)
            .map(|chunk| chunk.data.clone())
            .collect();
        result.push(W3dFxShader {
            name: name(&info.data[..32]),
            technique: info.data[32],
            raw_constants,
        });
    }
    Ok(result)
}

fn decode_material_info(root: &W3dChunk) -> Result<Option<W3dMaterialInfo>, W3dError> {
    let Some(data) = optional_child(root, 0x028) else {
        return Ok(None);
    };
    ensure(data, 16, root.header.chunk_type, 0x028)?;
    Ok(Some(W3dMaterialInfo {
        pass_count: u32_at(data, 0),
        vertex_material_count: u32_at(data, 4),
        shader_count: u32_at(data, 8),
        texture_count: u32_at(data, 12),
    }))
}

fn validate_references(chunk: u32, indices: &[u32], table_count: usize) -> Result<(), W3dError> {
    if indices.is_empty() {
        return Ok(());
    }
    if table_count == 0 {
        return Err(W3dError::InvalidMaterialReference {
            chunk,
            index: indices[0],
            count: 0,
        });
    }
    for index in indices {
        if *index as usize >= table_count {
            return Err(W3dError::InvalidMaterialReference {
                chunk,
                index: *index,
                count: table_count,
            });
        }
    }
    Ok(())
}

fn decode_texture_stage(
    stage: &W3dChunk,
    triangle_count: usize,
    texture_count: usize,
) -> Result<W3dTextureStage, W3dError> {
    let texture_ids = optional_child(stage, 0x049)
        .map(|data| decode_indices(stage.header.chunk_type, 0x049, data, triangle_count))
        .transpose()?
        .unwrap_or_default();
    validate_references(0x049, &texture_ids, texture_count)?;

    let texcoords = if let Some(data) = optional_child(stage, 0x04a) {
        if data.len() % 8 != 0 {
            return Err(invalid_array(stage.header.chunk_type, 0x04a, 8, data.len()));
        }
        data.chunks_exact(8)
            .map(|p| [f32_at(p, 0), 1.0 - f32_at(p, 4)])
            .collect()
    } else {
        Vec::new()
    };

    let triangle_texcoord_indices = if let Some(data) = optional_child(stage, 0x04b) {
        let expected = triangle_count
            .checked_mul(12)
            .ok_or_else(|| invalid_array(stage.header.chunk_type, 0x04b, 12, data.len()))?;
        if data.len() != expected {
            return Err(invalid_array(
                stage.header.chunk_type,
                0x04b,
                12,
                data.len(),
            ));
        }
        let indices: Vec<[u32; 3]> = data
            .chunks_exact(12)
            .map(|p| [u32_at(p, 0), u32_at(p, 4), u32_at(p, 8)])
            .collect();
        for (triangle, face) in indices.iter().enumerate() {
            for index in face {
                if *index as usize >= texcoords.len() {
                    return Err(W3dError::InvalidTextureCoordinateIndex {
                        triangle,
                        index: *index,
                        texcoord_count: texcoords.len(),
                    });
                }
            }
        }
        indices
    } else {
        Vec::new()
    };
    Ok(W3dTextureStage {
        texture_ids,
        texcoords,
        triangle_texcoord_indices,
    })
}

fn decode_material_pass(
    pass: &W3dChunk,
    vertex_count: usize,
    triangle_count: usize,
    vertex_material_count: usize,
    shader_count: usize,
    texture_count: usize,
    fx_shader_count: usize,
) -> Result<W3dMaterialPass, W3dError> {
    let vertex_material_ids = optional_child(pass, 0x039)
        .map(|data| decode_indices(pass.header.chunk_type, 0x039, data, vertex_count))
        .transpose()?
        .unwrap_or_default();
    validate_references(0x039, &vertex_material_ids, vertex_material_count)?;

    let shader_ids = optional_child(pass, 0x03a)
        .map(|data| decode_indices(pass.header.chunk_type, 0x03a, data, triangle_count))
        .transpose()?
        .unwrap_or_default();
    validate_references(0x03a, &shader_ids, shader_count)?;

    let fx_shader_ids = optional_child(pass, 0x03f)
        .map(|data| decode_indices(pass.header.chunk_type, 0x03f, data, triangle_count))
        .transpose()?
        .unwrap_or_default();
    validate_references(0x03f, &fx_shader_ids, fx_shader_count)?;
    let diffuse_colors = optional_child(pass, 0x03b)
        .map(|data| decode_rgba(pass.header.chunk_type, 0x03b, data, vertex_count))
        .transpose()?
        .unwrap_or_default();
    let diffuse_illumination = optional_child(pass, 0x03c)
        .map(|data| decode_rgb(pass.header.chunk_type, 0x03c, data, vertex_count))
        .transpose()?
        .unwrap_or_default();
    let specular_colors = optional_child(pass, 0x03e)
        .map(|data| decode_rgb(pass.header.chunk_type, 0x03e, data, vertex_count))
        .transpose()?
        .unwrap_or_default();

    let mut texture_stages = Vec::new();
    for stage in pass
        .children
        .iter()
        .filter(|c| c.header.chunk_type == 0x048)
    {
        texture_stages.push(decode_texture_stage(stage, triangle_count, texture_count)?);
    }
    Ok(W3dMaterialPass {
        vertex_material_ids,
        shader_ids,
        fx_shader_ids,
        diffuse_colors,
        diffuse_illumination,
        specular_colors,
        texture_stages,
    })
}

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

    let skin_influences = if let Some(bytes) = optional_child(root, 0x00e) {
        if bytes.len() % 8 != 0 {
            return Err(invalid_array(0x000, 0x00e, 8, bytes.len()));
        }
        let parsed: Vec<_> = bytes
            .chunks_exact(8)
            .map(|entry| W3dSkinInfluence {
                bone_index: u16_at(entry, 0),
            })
            .collect();
        if parsed.len() != vertex_count {
            return Err(invalid_array(0x000, 0x00e, 8, bytes.len()));
        }
        parsed
    } else {
        Vec::new()
    };

    let aab_tree = root
        .children
        .iter()
        .find(|c| c.header.chunk_type == 0x090)
        .map(|tree| super::collision::decode_aab_tree(tree, triangle_count))
        .transpose()?;
    let material_info = decode_material_info(root)?;
    let shaders = decode_shaders(root)?;
    let fx_shaders = decode_fx_shaders(root)?;
    let vertex_materials = decode_vertex_materials(root)?;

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
        material_passes.push(decode_material_pass(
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
