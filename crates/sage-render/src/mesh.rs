//! GPU-ready vertex formats and W3D mesh buffer upload.

use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use wgpu::util::DeviceExt;

use sage_w3d::W3dMesh;

use crate::RenderError;

/// Maximum number of bone matrices bound for a single mesh.
pub const MAX_SKIN_BONES: usize = 128;

/// Interleaved vertex layout shared by 3D meshes and generated render batches.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct RenderVertex {
    /// Object-space position.
    pub position: [f32; 3],
    /// Object-space normal.
    pub normal: [f32; 3],
    /// Texture coordinates.
    pub uv: [f32; 2],
    /// Vertex color and alpha.
    pub color: [f32; 4],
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
            position, normal, uv, color: [1.0; 4], splat_weights: [0.0; 4], bone_index: 0,
        }
    }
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
                    uv,
                    color,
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
        if indices.len() % 3 != 0 || indices.len() > u32::MAX as usize {
            return Err(RenderError::InvalidMesh("index count must be a representable triangle list".into()));
        }
        if vertices.len() > u32::MAX as usize {
            return Err(RenderError::InvalidMesh("vertex count exceeds 32-bit index space".into()));
        }
        if vertices.iter().flat_map(|vertex| vertex.position.iter().chain(vertex.normal.iter())
            .chain(vertex.uv.iter()).chain(vertex.color.iter()).chain(vertex.splat_weights.iter()))
            .any(|value| !value.is_finite())
        {
            return Err(RenderError::InvalidMesh("vertex attributes must be finite".into()));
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
        if matrices.iter().flat_map(|matrix| matrix.to_cols_array()).any(|value| !value.is_finite()) {
            return Err(RenderError::InvalidMesh("skinning matrices must contain finite values".into()));
        }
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
