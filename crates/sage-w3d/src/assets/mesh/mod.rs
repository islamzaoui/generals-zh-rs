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

// Mesh-header prelit flags, `w3d_file.h` lines 1204-1208.
const PRELIT_MASK: u32 = 0x0f00_0000;
const PRELIT_UNLIT: u32 = 0x0100_0000;
const PRELIT_VERTEX: u32 = 0x0200_0000;
const PRELIT_LIGHTMAP_MULTI_PASS: u32 = 0x0400_0000;
const PRELIT_LIGHTMAP_MULTI_TEXTURE: u32 = 0x0800_0000;

/// Selects the prelit material wrapper for a mesh, mirroring upstream
/// `meshmdlio.cpp` lines 332-379 and `read_prelit_material` (line 1583):
/// only the wrapper matching the selected prelit chunk ID is read, chosen
/// by walking the fallthrough chain `MULTI_TEXTURE` -> `MULTI_PASS` -> `VERTEX`
/// -> UNLIT. Upstream gates each step on the corresponding header flag and
/// on its global prelit mode (default `PRELIT_MODE_LIGHTMAP_MULTI_PASS`,
/// `ww3d.cpp` line 207); this crate has no global mode, so it keeps the
/// highest-quality flagged wrapper actually present in the file instead of
/// discarding multi-texture data. With no prelit bits set upstream leaves
/// `PrelitChunkID` at `0xffffffff` (line 1944) and reads only direct
/// material chunks, which is also the fallback here.
fn select_prelit_wrapper(root: &W3dChunk, attributes: u32) -> Option<&W3dChunk> {
    if attributes & PRELIT_MASK == 0 {
        return None;
    }
    for (flag, chunk_type) in [
        (PRELIT_LIGHTMAP_MULTI_TEXTURE, 0x026),
        (PRELIT_LIGHTMAP_MULTI_PASS, 0x025),
        (PRELIT_VERTEX, 0x024),
        (PRELIT_UNLIT, 0x023),
    ] {
        if attributes & flag != 0 {
            if let Some(wrapper) = root
                .children
                .iter()
                .find(|child| child.header.chunk_type == chunk_type)
            {
                return Some(wrapper);
            }
        }
    }
    None
}

/// Returns the chunk whose children hold material table `kind`: the selected
/// prelit wrapper when it contains that table (upstream reads the nested
/// tables inside the wrapper as if they were direct mesh children),
/// otherwise the mesh root itself.
fn material_source<'a>(
    root: &'a W3dChunk,
    prelit: Option<&'a W3dChunk>,
    kind: u32,
) -> &'a W3dChunk {
    prelit
        .filter(|wrapper| {
            wrapper
                .children
                .iter()
                .any(|child| child.header.chunk_type == kind)
        })
        .unwrap_or(root)
}

#[allow(clippy::too_many_lines, clippy::cast_possible_truncation)]
pub(super) fn decode_mesh(root: &W3dChunk) -> Result<W3dMesh, W3dError> {
    let data = child(root, 0x1f)?;
    ensure(data, 116, root.header.chunk_type, 0x1f)?;
    let vertex_count = usize::try_from(u32_at(data, 44))
        .map_err(|_| invalid_array(0x000, 0x002, 12, data.len()))?;
    let triangle_count = usize::try_from(u32_at(data, 40))
        .map_err(|_| invalid_array(0x000, 0x020, 32, data.len()))?;
    let material_count = u32_at(data, 48);

    // Obsolete chunks still dispatched upstream (`meshmdlio.cpp` read_chunks,
    // `w3d_obsolete.h`): 0x0d pre-set vertex colors are retained below, 0x21
    // per-triangle material ids are retained for multi-material meshes, and
    // 0x15 MATERIALS3 / 0x0f DAMAGE are not decoded into the modern material
    // model (upstream converts 0x15 into legacy material slots and ignores
    // 0x0f entirely); both remain available raw in `chunks`.
    let preset_vertex_colors = if let Some(bytes) = optional_child(root, 0x00d) {
        let expected = vertex_count
            .checked_mul(4)
            .ok_or_else(|| invalid_array(0x000, 0x00d, 4, bytes.len()))?;
        if bytes.len() != expected {
            return Err(invalid_array(0x000, 0x00d, 4, bytes.len()));
        }
        bytes
            .chunks_exact(4)
            .map(|entry| [entry[0], entry[1], entry[2]])
            .collect()
    } else {
        Vec::new()
    };
    let per_triangle_material_ids = if material_count == 1 {
        // Upstream `read_per_tri_materials` returns without reading.
        Vec::new()
    } else if let Some(bytes) = optional_child(root, 0x021) {
        let expected = triangle_count
            .checked_mul(2)
            .ok_or_else(|| invalid_array(0x000, 0x021, 2, bytes.len()))?;
        if bytes.len() != expected {
            return Err(invalid_array(0x000, 0x021, 2, bytes.len()));
        }
        bytes
            .chunks_exact(2)
            .map(|entry| u16_at(entry, 0))
            .collect()
    } else {
        Vec::new()
    };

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
    let points = optional_child(root, 0x440)
        .map(|bytes| {
            decode_vec3_array(bytes, 0x000, 0x440)
                .map(|vertices| vertices.into_iter().map(|vertex| vertex.value).collect())
        })
        .transpose()?
        .unwrap_or_default();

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
    let attributes = u32_at(data, 4);
    let prelit_wrapper = select_prelit_wrapper(root, attributes);
    let material_info =
        materials::decode_material_info(material_source(root, prelit_wrapper, 0x028))?;
    let shaders = materials::decode_shaders(material_source(root, prelit_wrapper, 0x029))?;
    let fx_shaders = materials::decode_fx_shaders(material_source(root, prelit_wrapper, 0x050))?;
    let vertex_materials =
        materials::decode_vertex_materials(material_source(root, prelit_wrapper, 0x02a))?;

    let mut textures = Vec::new();
    let texture_source = material_source(root, prelit_wrapper, 0x030);
    if let Some(table) = texture_source
        .children
        .iter()
        .find(|c| c.header.chunk_type == 0x030)
    {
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

    // Upstream reads direct pass chunks and the selected prelit wrapper's
    // pass chunks in file order (meshmdlio.cpp read_chunks/read_prelit_material).
    let mut material_passes = Vec::new();
    let push_pass = |pass: &W3dChunk, passes: &mut Vec<super::W3dMaterialPass>| {
        passes.push(materials::decode_material_pass(
            pass,
            vertex_count,
            triangle_count,
            vertex_materials.len(),
            shaders.len(),
            textures.len(),
            fx_shaders.len(),
        )?);
        Ok::<(), W3dError>(())
    };
    for child in &root.children {
        if prelit_wrapper.is_some_and(|wrapper| std::ptr::eq(child, wrapper)) {
            for pass in child
                .children
                .iter()
                .filter(|c| c.header.chunk_type == 0x038)
            {
                push_pass(pass, &mut material_passes)?;
            }
        } else if child.header.chunk_type == 0x038 {
            push_pass(child, &mut material_passes)?;
        }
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
        attributes,
        prelit_chunk_type: prelit_wrapper.map(|wrapper| wrapper.header.chunk_type),
        name: name(&data[8..24]),
        container_name: name(&data[24..40]),
        triangle_count: triangle_count as u32,
        vertex_count: vertex_count as u32,
        material_count,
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
        points,
        triangles,
        texcoords,
        triangle_texcoord_indices,
        vertex_colors,
        preset_vertex_colors,
        per_triangle_material_ids,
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
