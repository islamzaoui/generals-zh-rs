//! Ported from: Core/Libraries/Source/WWVegas/WW3D2/meshmdlio.cpp and `w3d_file.h`.
//! W3D mesh material-pass, shader, vertex-material, and texture-stage decoders.

use crate::W3dError;

use super::geometry;

use super::super::{
    W3dFxShader, W3dMaterialInfo, W3dMaterialPass, W3dShader, W3dTextureStage, W3dVertexMaterial,
    W3dVertexMaterialInfo,
    common::{ensure, f32_at, invalid_array, name, optional_child, u32_at},
};

use crate::W3dChunk;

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

pub(super) fn decode_shaders(root: &W3dChunk) -> Result<Vec<W3dShader>, W3dError> {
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

pub(super) fn decode_vertex_materials(root: &W3dChunk) -> Result<Vec<W3dVertexMaterial>, W3dError> {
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

pub(super) fn decode_fx_shaders(root: &W3dChunk) -> Result<Vec<W3dFxShader>, W3dError> {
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
        // 0x053 constants stay raw: `w3d_file.h` (lines 392, 951-960) only
        // documents them as "a constant name and value" typed by
        // `W3D_FX_SHADER_CONSTANT_TYPES`, and the pinned WW3D2 tree contains
        // no reader for this chunk (no FX handling in `meshmdlio.cpp` or
        // `meshgeometry.cpp`), so no record layout can be mirrored.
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

pub(super) fn decode_material_info(root: &W3dChunk) -> Result<Option<W3dMaterialInfo>, W3dError> {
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

fn decode_texture_stage(
    stage: &W3dChunk,
    triangle_count: usize,
    texture_count: usize,
) -> Result<W3dTextureStage, W3dError> {
    let texture_ids = optional_child(stage, 0x049)
        .map(|data| geometry::decode_indices(stage.header.chunk_type, 0x049, data, triangle_count))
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

pub(super) fn decode_material_pass(
    pass: &W3dChunk,
    vertex_count: usize,
    triangle_count: usize,
    vertex_material_count: usize,
    shader_count: usize,
    texture_count: usize,
    fx_shader_count: usize,
) -> Result<W3dMaterialPass, W3dError> {
    let vertex_material_ids = optional_child(pass, 0x039)
        .map(|data| geometry::decode_indices(pass.header.chunk_type, 0x039, data, vertex_count))
        .transpose()?
        .unwrap_or_default();
    validate_references(0x039, &vertex_material_ids, vertex_material_count)?;

    let shader_ids = optional_child(pass, 0x03a)
        .map(|data| geometry::decode_indices(pass.header.chunk_type, 0x03a, data, triangle_count))
        .transpose()?
        .unwrap_or_default();
    validate_references(0x03a, &shader_ids, shader_count)?;

    let fx_shader_ids = optional_child(pass, 0x03f)
        .map(|data| geometry::decode_indices(pass.header.chunk_type, 0x03f, data, triangle_count))
        .transpose()?
        .unwrap_or_default();
    validate_references(0x03f, &fx_shader_ids, fx_shader_count)?;
    let diffuse_colors = optional_child(pass, 0x03b)
        .map(|data| geometry::decode_rgba(pass.header.chunk_type, 0x03b, data, vertex_count))
        .transpose()?
        .unwrap_or_default();
    let diffuse_illumination = optional_child(pass, 0x03c)
        .map(|data| geometry::decode_rgb(pass.header.chunk_type, 0x03c, data, vertex_count))
        .transpose()?
        .unwrap_or_default();
    let specular_colors = optional_child(pass, 0x03e)
        .map(|data| geometry::decode_rgb(pass.header.chunk_type, 0x03e, data, vertex_count))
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
