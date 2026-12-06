//! W3D mesh upload paths that build GPU buffers from decoded asset data.
//!
//! Ported from: Core/Libraries/Source/WWVegas/WW3D2/meshgeometry.cpp and
//! `GeneralsMD/Code/Libraries/Source/WWVegas/WW3D2/meshmatdesc.cpp` at the pinned upstream revision.

#![allow(
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    clippy::type_complexity
)]

use std::collections::BTreeMap;

use glam::Mat4;
use sage_w3d::W3dMesh;

use crate::RenderError;
use crate::mesh::gpu_mesh::GpuMesh;
use crate::mesh::mapper::mapper_config;
use crate::mesh::material::{GpuMaterialBatch, material_color_usage, material_vertex_colors};
use crate::mesh::vertex::{
    MAX_SKIN_BONES, MAX_W3D_TEXTURE_STAGES, RenderVertex, validate_w3d_texture_stage_count,
};

impl GpuMesh {
    /// Uploads decoded W3D positions, normals, triangles, and skin bone indices.
    ///
    /// W3D stage-zero UV coordinates and first-pass vertex colors are expanded
    /// across face vertices, preserving UV seams. Missing normals use an up
    /// vector and missing skin data uses the identity bone.
    ///
    /// # Errors
    /// Returns an error if geometry is missing or bone indices exceed the palette.
    pub fn from_w3d(
        device: &wgpu::Device,
        mesh: &W3dMesh,
        transform_layout: &wgpu::BindGroupLayout,
        bone_layout: &wgpu::BindGroupLayout,
    ) -> Result<Self, RenderError> {
        if mesh.vertices.is_empty() || mesh.triangles.is_empty() {
            return Err(RenderError::InvalidMesh(
                "W3D mesh has no vertex or triangle data".into(),
            ));
        }
        let mut vertices = Vec::with_capacity(mesh.triangles.len() * 3);
        let mut indices = Vec::with_capacity(mesh.triangles.len() * 3);
        for (triangle_index, triangle) in mesh.triangles.iter().enumerate() {
            for corner in 0..3 {
                let source_index = triangle.vertex_indices[corner] as usize;
                let position = mesh.vertices.get(source_index).ok_or_else(|| {
                    RenderError::InvalidMesh("triangle references a missing vertex".into())
                })?;
                let normal = mesh
                    .normals
                    .get(source_index)
                    .map_or([0.0, 1.0, 0.0], |v| v.value);
                let bone = mesh
                    .skin_influences
                    .get(source_index)
                    .map_or(0, |v| u32::from(v.bone_index));
                if bone as usize >= MAX_SKIN_BONES {
                    return Err(RenderError::InvalidMesh(format!(
                        "bone index {bone} exceeds renderer limit"
                    )));
                }
                let uv_index = mesh
                    .triangle_texcoord_indices
                    .get(triangle_index)
                    .map(|indices| indices[corner] as usize)
                    .or_else(|| {
                        (mesh.texcoords.len() == mesh.vertices.len()).then_some(source_index)
                    });
                let uv = uv_index
                    .and_then(|index| mesh.texcoords.get(index).copied())
                    .unwrap_or([0.0, 0.0]);
                let color = mesh
                    .vertex_colors
                    .get(source_index)
                    .map_or([1.0; 4], |rgba| {
                        [
                            f32::from(rgba[0]) / 255.0,
                            f32::from(rgba[1]) / 255.0,
                            f32::from(rgba[2]) / 255.0,
                            f32::from(rgba[3]) / 255.0,
                        ]
                    });
                vertices.push(RenderVertex {
                    position: position.value,
                    normal,
                    uv,
                    uv1: uv,
                    uv2: uv,
                    uv3: uv,
                    color,
                    ambient: [1.0; 3],
                    emissive: [0.0; 3],
                    specular: [0.0; 3],
                    splat_weights: [0.0; 4],
                    bone_index: bone,
                    mapper_codes: [0; 4],
                    mapper_params0: [1.0, 1.0, 0.0, 0.0],
                    mapper_params1: [1.0, 1.0, 0.0, 0.0],
                    mapper_extra_params0: [1.0, 1.0, 0.0, 0.0],
                    mapper_extra_params1: [1.0, 1.0, 0.0, 0.0],
                    material_flags: 0,
                });
                indices.push((vertices.len() - 1) as u32);
            }
        }
        Self::from_vertices(
            device,
            &vertices,
            &indices,
            Mat4::IDENTITY,
            transform_layout,
            bone_layout,
        )
    }

    /// Uploads W3D geometry as one GPU batch per distinct shader/texture selection.
    ///
    /// The first available diffuse-color array takes precedence. When absent,
    /// each vertex uses its bound vertex-material diffuse color and opacity.
    /// Texture-stage UV seams are expanded before grouping, so the resulting
    /// batches do not lose per-face texture coordinates.
    ///
    /// # Errors
    /// Returns an error if the pass/stage is invalid or the geometry cannot be uploaded.
    pub fn from_w3d_material_batches(
        device: &wgpu::Device,
        source: &W3dMesh,
        pass_index: usize,
        stage_index: usize,
        transform_layout: &wgpu::BindGroupLayout,
        bone_layout: &wgpu::BindGroupLayout,
    ) -> Result<Vec<GpuMaterialBatch>, RenderError> {
        if source.vertices.is_empty() || source.triangles.is_empty() {
            return Err(RenderError::InvalidMesh(
                "W3D mesh has no vertex or triangle data".into(),
            ));
        }
        let pass = source.material_passes.get(pass_index).ok_or_else(|| {
            RenderError::InvalidMesh(format!("W3D material pass {pass_index} is absent"))
        })?;
        validate_w3d_texture_stage_count(pass.texture_stages.len())?;
        if stage_index >= MAX_W3D_TEXTURE_STAGES {
            return Err(RenderError::InvalidMesh(format!(
                "W3D texture stage index {stage_index} exceeds the pinned WW3D2 limit"
            )));
        }
        let stage = pass.texture_stages.get(stage_index);
        let color_usage = material_color_usage(source, pass);
        let mut groups: BTreeMap<
            (Option<u32>, Option<u32>, Option<u32>),
            (Vec<RenderVertex>, Vec<u32>),
        > = BTreeMap::new();

        let index_for = |values: &[u32], fallback: usize| -> Option<u32> {
            if values.len() == 1 {
                values.first().copied()
            } else {
                values.get(fallback).copied()
            }
        };
        for (triangle_index, triangle) in source.triangles.iter().enumerate() {
            let shader_id = index_for(&pass.shader_ids, triangle_index);
            let fx_shader_id = index_for(&pass.fx_shader_ids, triangle_index);
            let texture_id = stage.and_then(|stage| index_for(&stage.texture_ids, triangle_index));
            let entry = groups
                .entry((shader_id, texture_id, fx_shader_id))
                .or_insert_with(|| (Vec::new(), Vec::new()));
            let (vertices, indices) = entry;

            for corner in 0..3 {
                let source_index = triangle.vertex_indices[corner] as usize;
                let position = source.vertices.get(source_index).ok_or_else(|| {
                    RenderError::InvalidMesh("triangle references a missing vertex".into())
                })?;
                let normal = source
                    .normals
                    .get(source_index)
                    .map_or([0.0, 1.0, 0.0], |value| value.value);
                let bone = source
                    .skin_influences
                    .get(source_index)
                    .map_or(0, |value| u32::from(value.bone_index));
                if bone as usize >= MAX_SKIN_BONES {
                    return Err(RenderError::InvalidMesh(format!(
                        "bone index {bone} exceeds renderer limit"
                    )));
                }

                let uv_index = stage.and_then(|stage| {
                    stage
                        .triangle_texcoord_indices
                        .get(triangle_index)
                        .map(|indices| indices[corner] as usize)
                        .or_else(|| {
                            (stage.texcoords.len() == source.vertices.len()).then_some(source_index)
                        })
                });
                let uv = uv_index
                    .and_then(|index| stage.and_then(|stage| stage.texcoords.get(index).copied()))
                    .unwrap_or([0.0, 0.0]);

                let vertex_material_id = index_for(&pass.vertex_material_ids, source_index)
                    .map_or(0, |value| value as usize);
                let material_entry = source.vertex_materials.get(vertex_material_id);
                let material = material_entry.and_then(|material| material.info);
                let mapper0 = mapper_config(material_entry, 0)?;
                let mapper1 = mapper_config(material_entry, 1)?;
                let material_colors = material_vertex_colors(
                    material,
                    pass.diffuse_colors.get(source_index).copied(),
                    pass.diffuse_illumination.get(source_index).copied(),
                    color_usage,
                );
                let color = material_colors.diffuse;
                let specular = pass.specular_colors.get(source_index).map_or_else(
                    || material.map_or([0.0; 3], |m| m.specular.map(|v| f32::from(v) / 255.0)),
                    |rgb| rgb.map(|v| f32::from(v) / 255.0),
                );
                let ambient = material_colors.ambient;
                let emissive = material_colors.emissive;
                let mut stage_uvs = [[0.0; 2]; 4];
                stage_uvs[stage_index.min(3)] = uv;
                vertices.push(RenderVertex {
                    position: position.value,
                    normal,
                    uv,
                    uv1: stage_uvs[1],
                    uv2: stage_uvs[2],
                    uv3: stage_uvs[3],
                    color,
                    ambient,
                    emissive,
                    specular,
                    splat_weights: [0.0; 4],
                    bone_index: bone,
                    mapper_codes: [
                        mapper0.code,
                        mapper1.code,
                        mapper0.flags | (mapper1.flags << 1),
                        material
                            .map_or(1.0, |info| {
                                if info.shininess.is_finite() {
                                    info.shininess.max(1.0)
                                } else {
                                    1.0
                                }
                            })
                            .to_bits(),
                    ],
                    mapper_params0: mapper0.params,
                    mapper_params1: mapper1.params,
                    mapper_extra_params0: mapper0.extra,
                    mapper_extra_params1: mapper1.extra,
                    material_flags: material.map_or(0, |info| info.attributes),
                });
                indices.push((vertices.len() - 1) as u32);
            }
        }

        let mut batches = Vec::with_capacity(groups.len());
        for ((shader_id, texture_id, fx_shader_id), (vertices, indices)) in groups {
            let mesh = Self::from_vertices(
                device,
                &vertices,
                &indices,
                Mat4::IDENTITY,
                transform_layout,
                bone_layout,
            )?;
            let shader = shader_id.and_then(|id| source.shaders.get(id as usize).copied());
            let fx_shader = fx_shader_id
                .and_then(|id| source.fx_shaders.get(id as usize))
                .cloned();
            let texture_name = texture_id
                .and_then(|id| source.textures.get(id as usize))
                .map(|texture| texture.name.clone());
            batches.push(GpuMaterialBatch {
                pass_index,
                shader_id,
                texture_id,
                fx_shader_id,
                shader,
                fx_shader,
                texture_name: texture_name.clone(),
                texture_stage_names: vec![texture_name],
                stage_count: u32::from(stage.is_some()),
                mesh,
            });
        }
        Ok(batches)
    }

    /// Uploads every texture stage in one W3D material pass.
    ///
    /// Geometry is split only when a face changes shader, FX shader, or one
    /// of the stage texture IDs. Per-stage UV seams are expanded independently.
    /// A retail WW3D2 material pass binds up to two texture stages; one W3D
    /// mesh may contain up to four separately indexed material passes.
    ///
    /// # Errors
    /// Returns an error for missing geometry, invalid passes, more than two
    /// texture stages, missing vertex references, or a bone index outside the palette.
    pub fn from_w3d_full_material_pass_batches(
        device: &wgpu::Device,
        source: &W3dMesh,
        pass_index: usize,
        transform_layout: &wgpu::BindGroupLayout,
        bone_layout: &wgpu::BindGroupLayout,
    ) -> Result<Vec<GpuMaterialBatch>, RenderError> {
        if source.vertices.is_empty() || source.triangles.is_empty() {
            return Err(RenderError::InvalidMesh(
                "W3D mesh has no vertex or triangle data".into(),
            ));
        }
        let pass = source.material_passes.get(pass_index).ok_or_else(|| {
            RenderError::InvalidMesh(format!("W3D material pass {pass_index} is absent"))
        })?;
        validate_w3d_texture_stage_count(pass.texture_stages.len())?;
        let color_usage = material_color_usage(source, pass);
        let index_for = |values: &[u32], fallback: usize| -> Option<u32> {
            if values.len() == 1 {
                values.first().copied()
            } else {
                values.get(fallback).copied()
            }
        };
        let mut groups: BTreeMap<
            (Option<u32>, Option<u32>, Vec<Option<u32>>),
            (Vec<RenderVertex>, Vec<u32>),
        > = BTreeMap::new();
        for (triangle_index, triangle) in source.triangles.iter().enumerate() {
            let shader_id = index_for(&pass.shader_ids, triangle_index);
            let fx_shader_id = index_for(&pass.fx_shader_ids, triangle_index);
            let texture_ids: Vec<Option<u32>> = pass
                .texture_stages
                .iter()
                .map(|stage| index_for(&stage.texture_ids, triangle_index))
                .collect();
            let entry = groups
                .entry((shader_id, fx_shader_id, texture_ids))
                .or_insert_with(|| (Vec::new(), Vec::new()));
            let (vertices, indices) = entry;
            for corner in 0..3 {
                let source_index = triangle.vertex_indices[corner] as usize;
                let position = source.vertices.get(source_index).ok_or_else(|| {
                    RenderError::InvalidMesh("triangle references a missing vertex".into())
                })?;
                let normal = source
                    .normals
                    .get(source_index)
                    .map_or([0.0, 1.0, 0.0], |v| v.value);
                let bone = source
                    .skin_influences
                    .get(source_index)
                    .map_or(0, |v| u32::from(v.bone_index));
                if bone as usize >= MAX_SKIN_BONES {
                    return Err(RenderError::InvalidMesh(format!(
                        "bone index {bone} exceeds renderer limit"
                    )));
                }
                let mut stage_uvs = [[0.0; 2]; 4];
                for (stage_index, stage) in pass.texture_stages.iter().enumerate() {
                    let uv_index = stage
                        .triangle_texcoord_indices
                        .get(triangle_index)
                        .map(|face| face[corner] as usize)
                        .or_else(|| {
                            (stage.texcoords.len() == source.vertices.len()).then_some(source_index)
                        });
                    if let Some(uv) = uv_index
                        .and_then(|index| stage.texcoords.get(index))
                        .copied()
                    {
                        stage_uvs[stage_index] = uv;
                    }
                }
                let material_id =
                    index_for(&pass.vertex_material_ids, source_index).unwrap_or(0) as usize;
                let material_entry = source.vertex_materials.get(material_id);
                let material = material_entry.and_then(|item| item.info);
                let mapper0 = mapper_config(material_entry, 0)?;
                let mapper1 = mapper_config(material_entry, 1)?;
                let material_colors = material_vertex_colors(
                    material,
                    pass.diffuse_colors.get(source_index).copied(),
                    pass.diffuse_illumination.get(source_index).copied(),
                    color_usage,
                );
                let color = material_colors.diffuse;
                let specular = pass.specular_colors.get(source_index).map_or_else(
                    || material.map_or([0.0; 3], |m| m.specular.map(|v| f32::from(v) / 255.0)),
                    |rgb| rgb.map(|v| f32::from(v) / 255.0),
                );
                let ambient = material_colors.ambient;
                let emissive = material_colors.emissive;
                vertices.push(RenderVertex {
                    position: position.value,
                    normal,
                    uv: stage_uvs[0],
                    uv1: stage_uvs[1],
                    uv2: stage_uvs[2],
                    uv3: stage_uvs[3],
                    color,
                    ambient,
                    emissive,
                    specular,
                    splat_weights: [0.0; 4],
                    bone_index: bone,
                    mapper_codes: [
                        mapper0.code,
                        mapper1.code,
                        mapper0.flags | (mapper1.flags << 1),
                        material
                            .map_or(1.0, |info| {
                                if info.shininess.is_finite() {
                                    info.shininess.max(1.0)
                                } else {
                                    1.0
                                }
                            })
                            .to_bits(),
                    ],
                    mapper_params0: mapper0.params,
                    mapper_params1: mapper1.params,
                    mapper_extra_params0: mapper0.extra,
                    mapper_extra_params1: mapper1.extra,
                    material_flags: material.map_or(0, |info| info.attributes),
                });
                indices.push((vertices.len() - 1) as u32);
            }
        }
        let mut batches = Vec::with_capacity(groups.len());
        for ((shader_id, fx_shader_id, texture_ids), (vertices, indices)) in groups {
            let mesh = Self::from_vertices(
                device,
                &vertices,
                &indices,
                Mat4::IDENTITY,
                transform_layout,
                bone_layout,
            )?;
            let stage_names: Vec<Option<String>> = texture_ids
                .iter()
                .map(|id| {
                    id.and_then(|id| source.textures.get(id as usize))
                        .map(|texture| texture.name.clone())
                })
                .collect();
            let texture_name = stage_names.first().cloned().flatten();
            let texture_id = texture_ids.first().copied().flatten();
            let shader = shader_id.and_then(|id| source.shaders.get(id as usize).copied());
            let fx_shader = fx_shader_id
                .and_then(|id| source.fx_shaders.get(id as usize))
                .cloned();
            batches.push(GpuMaterialBatch {
                pass_index,
                shader_id,
                texture_id,
                fx_shader_id,
                shader,
                fx_shader,
                texture_name,
                texture_stage_names: stage_names,
                stage_count: texture_ids.len() as u32,
                mesh,
            });
        }
        Ok(batches)
    }
}
