//! GPU-ready vertex formats and W3D mesh buffer upload.

use std::collections::BTreeMap;

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use wgpu::util::DeviceExt;

use sage_w3d::W3dMesh;

use crate::RenderError;

/// Maximum number of bone matrices bound for a single mesh.
pub const MAX_SKIN_BONES: usize = 128;

/// Interleaved vertex layout shared by 3D meshes and generated render batches.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct RenderVertex {
    /// Object-space position.
    pub position: [f32; 3],
    /// Object-space normal.
    pub normal: [f32; 3],
    /// Texture coordinates.
    pub uv: [f32; 2],
    /// Texture coordinates for W3D texture stage one.
    pub uv1: [f32; 2],
    /// Texture coordinates for W3D texture stage two.
    pub uv2: [f32; 2],
    /// Texture coordinates for W3D texture stage three.
    pub uv3: [f32; 2],
    /// Vertex color and alpha.
    pub color: [f32; 4],
    /// Per-vertex ambient material color.
    pub ambient: [f32; 3],
    /// Per-vertex emissive material color.
    pub emissive: [f32; 3],
    /// Per-vertex specular color for secondary-gradient shading.
    pub specular: [f32; 3],
    /// Four normalized terrain splat weights; zero for ordinary meshes.
    pub splat_weights: [f32; 4],
    /// Single W3D bone index; defaults to identity bone zero.
    pub bone_index: u32,
}

impl RenderVertex {
    /// Creates an unskinned white vertex without terrain splat weights.
    #[must_use]
    pub const fn new(position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> Self {
        Self {
            position, normal, uv, uv1: uv, uv2: uv, uv3: uv,
            color: [1.0; 4], ambient: [1.0; 3], emissive: [0.0; 3],
            specular: [0.0; 3], splat_weights: [0.0; 4], bone_index: 0,
        }
    }
}


/// A GPU mesh batch corresponding to one W3D material-pass state.
pub struct GpuMaterialBatch {
    /// Index of the W3D material pass.
    pub pass_index: usize,
    /// First-stage shader identifier, when the pass supplies one.
    pub shader_id: Option<u32>,
    /// First texture-stage texture identifier, when supplied.
    pub texture_id: Option<u32>,
    /// FX shader identifier, when the pass supplies one.
    pub fx_shader_id: Option<u32>,
    /// Decoded fixed-function shader state.
    pub shader: Option<sage_w3d::W3dShader>,
    /// Referenced texture filename, when the texture table contains the ID.
    pub texture_name: Option<String>,
    /// Texture filenames bound to each texture stage in this material pass.
    pub texture_stage_names: Vec<Option<String>>,
    /// Number of texture stages in this material pass.
    pub stage_count: u32,
    /// Uploaded geometry for this material group.
    pub mesh: GpuMesh,
}

/// Vertex and index buffers representing one renderable object.
pub struct GpuMesh {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    transform_buffer: wgpu::Buffer,
    transform_bind_group: wgpu::BindGroup,
    bone_buffer: wgpu::Buffer,
    bone_bind_group: wgpu::BindGroup,
    index_count: u32,
}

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
            return Err(RenderError::InvalidMesh("W3D mesh has no vertex or triangle data".into()));
        }
        let mut vertices = Vec::with_capacity(mesh.triangles.len() * 3);
        let mut indices = Vec::with_capacity(mesh.triangles.len() * 3);
        for (triangle_index, triangle) in mesh.triangles.iter().enumerate() {
            for corner in 0..3 {
                let source_index = triangle.vertex_indices[corner] as usize;
                let position = mesh.vertices.get(source_index)
                    .ok_or_else(|| RenderError::InvalidMesh("triangle references a missing vertex".into()))?;
                let normal = mesh.normals.get(source_index).map_or([0.0, 1.0, 0.0], |v| v.value);
                let bone = mesh.skin_influences.get(source_index).map_or(0, |v| u32::from(v.bone_index));
                if bone as usize >= MAX_SKIN_BONES {
                    return Err(RenderError::InvalidMesh(format!("bone index {bone} exceeds renderer limit")));
                }
                let uv_index = mesh.triangle_texcoord_indices.get(triangle_index)
                    .map(|indices| indices[corner] as usize)
                    .or_else(|| (mesh.texcoords.len() == mesh.vertices.len()).then_some(source_index));
                let uv = uv_index.and_then(|index| mesh.texcoords.get(index).copied()).unwrap_or([0.0, 0.0]);
                let color = mesh.vertex_colors.get(source_index).map_or([1.0; 4], |rgba| [
                    f32::from(rgba[0]) / 255.0,
                    f32::from(rgba[1]) / 255.0,
                    f32::from(rgba[2]) / 255.0,
                    f32::from(rgba[3]) / 255.0,
                ]);
                vertices.push(RenderVertex {
                    position: position.value,
                    normal,
                    uv, uv1: uv, uv2: uv, uv3: uv,
                    color, ambient: [1.0; 3], emissive: [0.0; 3],
                    specular: [0.0; 3],
                    splat_weights: [0.0; 4],
                    bone_index: bone,
                });
                indices.push((vertices.len() - 1) as u32);
            }
        }
        Self::from_vertices(
            device, &vertices, &indices, Mat4::IDENTITY, transform_layout, bone_layout,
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
            return Err(RenderError::InvalidMesh("W3D mesh has no vertex or triangle data".into()));
        }
        let pass = source.material_passes.get(pass_index)
            .ok_or_else(|| RenderError::InvalidMesh(format!("W3D material pass {pass_index} is absent")))?;
        let stage = pass.texture_stages.get(stage_index);
        let mut groups: BTreeMap<(Option<u32>, Option<u32>, Option<u32>), (Vec<RenderVertex>, Vec<u32>)> =
            BTreeMap::new();

        let index_for = |values: &[u32], fallback: usize| -> Option<u32> {
            if values.len() == 1 { values.first().copied() }
            else { values.get(fallback).copied() }
        };
        for (triangle_index, triangle) in source.triangles.iter().enumerate() {
            let shader_id = index_for(&pass.shader_ids, triangle_index);
            let fx_shader_id = index_for(&pass.fx_shader_ids, triangle_index);
            let texture_id = stage.and_then(|stage| index_for(&stage.texture_ids, triangle_index));
            let entry = groups.entry((shader_id, texture_id, fx_shader_id))
                .or_insert_with(|| (Vec::new(), Vec::new()));
            let (vertices, indices) = entry;

            for corner in 0..3 {
                let source_index = triangle.vertex_indices[corner] as usize;
                let position = source.vertices.get(source_index)
                    .ok_or_else(|| RenderError::InvalidMesh("triangle references a missing vertex".into()))?;
                let normal = source.normals.get(source_index)
                    .map_or([0.0, 1.0, 0.0], |value| value.value);
                let bone = source.skin_influences.get(source_index)
                    .map_or(0, |value| u32::from(value.bone_index));
                if bone as usize >= MAX_SKIN_BONES {
                    return Err(RenderError::InvalidMesh(format!("bone index {bone} exceeds renderer limit")));
                }

                let uv_index = stage.and_then(|stage| {
                    stage.triangle_texcoord_indices.get(triangle_index)
                        .map(|indices| indices[corner] as usize)
                        .or_else(|| (stage.texcoords.len() == source.vertices.len()).then_some(source_index))
                });
                let uv = uv_index
                    .and_then(|index| stage.and_then(|stage| stage.texcoords.get(index).copied()))
                    .unwrap_or([0.0, 0.0]);

                let vertex_material_id = index_for(&pass.vertex_material_ids, source_index)
                    .map(|value| value as usize)
                    .unwrap_or(0);
                let material = source.vertex_materials.get(vertex_material_id).and_then(|material| material.info);
                let mut color = if let Some(rgba) = pass.diffuse_colors.get(source_index) {
                    [
                        f32::from(rgba[0]) / 255.0,
                        f32::from(rgba[1]) / 255.0,
                        f32::from(rgba[2]) / 255.0,
                        f32::from(rgba[3]) / 255.0,
                    ]
                } else if let Some(material) = material {
                    [
                        f32::from(material.diffuse[0]) / 255.0,
                        f32::from(material.diffuse[1]) / 255.0,
                        f32::from(material.diffuse[2]) / 255.0,
                        material.opacity.clamp(0.0, 1.0),
                    ]
                } else {
                    [1.0; 4]
                };
                if let Some(illumination) = pass.diffuse_illumination.get(source_index) {
                    for channel in 0..3 {
                        color[channel] *= f32::from(illumination[channel]) / 255.0;
                    }
                }
                let specular = pass.specular_colors.get(source_index).map_or_else(
                    || material.map_or([0.0; 3], |m| m.specular.map(|v| f32::from(v) / 255.0)),
                    |rgb| rgb.map(|v| f32::from(v) / 255.0),
                );
                let ambient = material.map_or([1.0; 3], |m| m.ambient.map(|v| f32::from(v) / 255.0));
                let emissive = material.map_or([0.0; 3], |m| m.emissive.map(|v| f32::from(v) / 255.0));
                let mut stage_uvs = [[0.0; 2]; 4];
                stage_uvs[stage_index.min(3)] = uv;
                vertices.push(RenderVertex {
                    position: position.value, normal, uv,
                    uv1: stage_uvs[1], uv2: stage_uvs[2], uv3: stage_uvs[3],
                    color, ambient, emissive, specular,
                    splat_weights: [0.0; 4], bone_index: bone,
                });
                indices.push((vertices.len() - 1) as u32);
            }
        }

        let mut batches = Vec::with_capacity(groups.len());
        for ((shader_id, texture_id, fx_shader_id), (vertices, indices)) in groups {
            let mesh = Self::from_vertices(
                device, &vertices, &indices, Mat4::IDENTITY, transform_layout, bone_layout,
            )?;
            let shader = shader_id.and_then(|id| source.shaders.get(id as usize).copied());
            let texture_name = texture_id.and_then(|id| source.textures.get(id as usize))
                .map(|texture| texture.name.clone());
            batches.push(GpuMaterialBatch {
                pass_index, shader_id, texture_id, fx_shader_id, shader,
                texture_name: texture_name.clone(), texture_stage_names: vec![texture_name],
                stage_count: u32::from(stage.is_some()), mesh,
            });
        }
        Ok(batches)
    }

    /// Uploads every texture stage in one W3D material pass.
    ///
    /// Geometry is split only when a face changes shader, FX shader, or one
    /// of the stage texture IDs. Per-stage UV seams are expanded independently.
    /// The default GPU material layout supports up to four simultaneous stages.
    ///
    /// # Errors
    /// Returns an error for missing geometry, invalid passes, more than four
    /// stages, missing vertex references, or a bone index outside the palette.
    pub fn from_w3d_full_material_pass_batches(
        device: &wgpu::Device,
        source: &W3dMesh,
        pass_index: usize,
        transform_layout: &wgpu::BindGroupLayout,
        bone_layout: &wgpu::BindGroupLayout,
    ) -> Result<Vec<GpuMaterialBatch>, RenderError> {
        if source.vertices.is_empty() || source.triangles.is_empty() {
            return Err(RenderError::InvalidMesh("W3D mesh has no vertex or triangle data".into()));
        }
        let pass = source.material_passes.get(pass_index)
            .ok_or_else(|| RenderError::InvalidMesh(format!("W3D material pass {pass_index} is absent")))?;
        if pass.texture_stages.len() > 4 {
            return Err(RenderError::InvalidMesh(format!(
                "W3D pass has {} texture stages; renderer supports at most four",
                pass.texture_stages.len()
            )));
        }
        let index_for = |values: &[u32], fallback: usize| -> Option<u32> {
            if values.len() == 1 { values.first().copied() } else { values.get(fallback).copied() }
        };
        let mut groups: BTreeMap<
            (Option<u32>, Option<u32>, Vec<Option<u32>>),
            (Vec<RenderVertex>, Vec<u32>)
        > = BTreeMap::new();
        for (triangle_index, triangle) in source.triangles.iter().enumerate() {
            let shader_id = index_for(&pass.shader_ids, triangle_index);
            let fx_shader_id = index_for(&pass.fx_shader_ids, triangle_index);
            let texture_ids: Vec<Option<u32>> = pass.texture_stages.iter()
                .map(|stage| index_for(&stage.texture_ids, triangle_index))
                .collect();
            let entry = groups.entry((shader_id, fx_shader_id, texture_ids))
                .or_insert_with(|| (Vec::new(), Vec::new()));
            let (vertices, indices) = entry;
            for corner in 0..3 {
                let source_index = triangle.vertex_indices[corner] as usize;
                let position = source.vertices.get(source_index)
                    .ok_or_else(|| RenderError::InvalidMesh("triangle references a missing vertex".into()))?;
                let normal = source.normals.get(source_index).map_or([0.0, 1.0, 0.0], |v| v.value);
                let bone = source.skin_influences.get(source_index).map_or(0, |v| u32::from(v.bone_index));
                if bone as usize >= MAX_SKIN_BONES {
                    return Err(RenderError::InvalidMesh(format!("bone index {bone} exceeds renderer limit")));
                }
                let mut stage_uvs = [[0.0; 2]; 4];
                for (stage_index, stage) in pass.texture_stages.iter().enumerate() {
                    let uv_index = stage.triangle_texcoord_indices.get(triangle_index)
                        .map(|face| face[corner] as usize)
                        .or_else(|| (stage.texcoords.len() == source.vertices.len()).then_some(source_index));
                    if let Some(uv) = uv_index.and_then(|index| stage.texcoords.get(index)).copied() {
                        stage_uvs[stage_index] = uv;
                    }
                }
                let material_id = index_for(&pass.vertex_material_ids, source_index).unwrap_or(0) as usize;
                let material = source.vertex_materials.get(material_id).and_then(|item| item.info);
                let mut color = if let Some(rgba) = pass.diffuse_colors.get(source_index) {
                    rgba.map(|value| f32::from(value) / 255.0)
                } else if let Some(material) = material {
                    [
                        f32::from(material.diffuse[0]) / 255.0,
                        f32::from(material.diffuse[1]) / 255.0,
                        f32::from(material.diffuse[2]) / 255.0,
                        material.opacity.clamp(0.0, 1.0),
                    ]
                } else { [1.0; 4] };
                if let Some(illumination) = pass.diffuse_illumination.get(source_index) {
                    for channel in 0..3 {
                        color[channel] *= f32::from(illumination[channel]) / 255.0;
                    }
                }
                let specular = pass.specular_colors.get(source_index).map_or_else(
                    || material.map_or([0.0; 3], |m| m.specular.map(|v| f32::from(v) / 255.0)),
                    |rgb| rgb.map(|v| f32::from(v) / 255.0),
                );
                let ambient = material.map_or([1.0; 3], |m| m.ambient.map(|v| f32::from(v) / 255.0));
                let emissive = material.map_or([0.0; 3], |m| m.emissive.map(|v| f32::from(v) / 255.0));
                vertices.push(RenderVertex {
                    position: position.value, normal,
                    uv: stage_uvs[0], uv1: stage_uvs[1], uv2: stage_uvs[2], uv3: stage_uvs[3],
                    color, ambient, emissive, specular,
                    splat_weights: [0.0; 4], bone_index: bone,
                });
                indices.push((vertices.len() - 1) as u32);
            }
        }
        let mut batches = Vec::with_capacity(groups.len());
        for ((shader_id, fx_shader_id, texture_ids), (vertices, indices)) in groups {
            let mesh = Self::from_vertices(
                device, &vertices, &indices, Mat4::IDENTITY, transform_layout, bone_layout,
            )?;
            let stage_names: Vec<Option<String>> = texture_ids.iter().map(|id| {
                id.and_then(|id| source.textures.get(id as usize)).map(|texture| texture.name.clone())
            }).collect();
            let texture_name = stage_names.first().cloned().flatten();
            let texture_id = texture_ids.first().copied().flatten();
            let shader = shader_id.and_then(|id| source.shaders.get(id as usize).copied());
            batches.push(GpuMaterialBatch {
                pass_index, shader_id, texture_id, fx_shader_id, shader,
                texture_name, texture_stage_names: stage_names,
                stage_count: texture_ids.len() as u32, mesh,
            });
        }
        Ok(batches)
    }

    /// Uploads arbitrary render vertices and triangle indices.
    ///
    /// This path is shared by generated terrain, water, shadows, roads, bridges,
    /// and 2D sprite geometry.
    ///
    /// # Errors
    /// Returns an error when a buffer is empty or an index is out of range.
    pub fn from_vertices(
        device: &wgpu::Device,
        vertices: &[RenderVertex],
        indices: &[u32],
        transform: Mat4,
        transform_layout: &wgpu::BindGroupLayout,
        bone_layout: &wgpu::BindGroupLayout,
    ) -> Result<Self, RenderError> {
        if vertices.is_empty() || indices.is_empty() {
            return Err(RenderError::InvalidMesh("render mesh cannot be empty".into()));
        }
        if indices.iter().any(|index| *index as usize >= vertices.len()) {
            return Err(RenderError::InvalidMesh("index buffer references a missing vertex".into()));
        }
        if vertices.iter().any(|vertex| vertex.bone_index as usize >= MAX_SKIN_BONES) {
            return Err(RenderError::InvalidMesh("vertex bone index exceeds renderer limit".into()));
        }
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-indices"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let matrix = transform.to_cols_array_2d();
        let transform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-transform"),
            contents: bytemuck::bytes_of(&matrix),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let transform_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sage-render-transform-bind-group"),
            layout: transform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: transform_buffer.as_entire_binding(),
            }],
        });
        let identity = [Mat4::IDENTITY.to_cols_array_2d(); MAX_SKIN_BONES];
        let bone_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-bone-matrices"),
            contents: bytemuck::cast_slice(&identity),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let bone_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sage-render-bone-bind-group"),
            layout: bone_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: bone_buffer.as_entire_binding(),
            }],
        });
        Ok(Self {
            vertex_buffer, index_buffer, transform_buffer, transform_bind_group,
            bone_buffer, bone_bind_group, index_count: indices.len() as u32,
        })
    }

    /// Replaces the model-to-world transform associated with this mesh.
    pub fn set_transform(&self, queue: &wgpu::Queue, transform: Mat4) {
        let matrix = transform.to_cols_array_2d();
        queue.write_buffer(&self.transform_buffer, 0, bytemuck::bytes_of(&matrix));
    }

    /// Uploads a skinning palette and resets unspecified entries to identity.
    ///
    /// # Errors
    /// Returns an error when more than 128 bone matrices are supplied.
    pub fn set_skinning_matrices(
        &self,
        queue: &wgpu::Queue,
        matrices: &[Mat4],
    ) -> Result<(), RenderError> {
        if matrices.len() > MAX_SKIN_BONES {
            return Err(RenderError::InvalidMesh(format!(
                "{} bone matrices exceed limit {MAX_SKIN_BONES}", matrices.len()
            )));
        }
        let mut palette = [Mat4::IDENTITY.to_cols_array_2d(); MAX_SKIN_BONES];
        for (target, matrix) in palette.iter_mut().zip(matrices) {
            *target = matrix.to_cols_array_2d();
        }
        queue.write_buffer(&self.bone_buffer, 0, bytemuck::cast_slice(&palette));
        Ok(())
    }

    /// Replaces vertex data for a dynamic mesh such as water or animated geometry.
    ///
    /// # Errors
    /// Returns an error when the supplied vertex count differs from the allocated buffer.
    pub fn update_vertices(
        &self,
        queue: &wgpu::Queue,
        vertices: &[RenderVertex],
    ) -> Result<(), RenderError> {
        let expected = self.vertex_buffer.size() as usize / std::mem::size_of::<RenderVertex>();
        if vertices.len() != expected {
            return Err(RenderError::InvalidMesh(format!(
                "dynamic vertex update has {} vertices, expected {expected}", vertices.len()
            )));
        }
        queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(vertices));
        Ok(())
    }

    /// Returns the number of triangle indices in this mesh.
    #[must_use]
    pub const fn index_count(&self) -> u32 { self.index_count }

    pub(crate) fn vertex_buffer(&self) -> &wgpu::Buffer { &self.vertex_buffer }
    pub(crate) fn index_buffer(&self) -> &wgpu::Buffer { &self.index_buffer }
    pub(crate) fn transform_bind_group(&self) -> &wgpu::BindGroup { &self.transform_bind_group }
    pub(crate) fn bone_bind_group(&self) -> &wgpu::BindGroup { &self.bone_bind_group }
}
