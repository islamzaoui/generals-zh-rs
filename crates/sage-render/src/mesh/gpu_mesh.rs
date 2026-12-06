//! GPU vertex/index buffers and per-mesh uniform bind groups.
//!
//! Ported from: Core/Libraries/Source/WWVegas/WW3D2/meshgeometry.cpp and
//! `GeneralsMD/Code/Libraries/Source/WWVegas/WW3D2/meshmatdesc.cpp` at the pinned upstream revision.

use glam::Mat4;
use wgpu::util::DeviceExt;

use crate::RenderError;
use crate::mesh::material::{indices_for_visibility, validate_skin_palette};
use crate::mesh::vertex::{MAX_SKIN_BONES, RenderVertex};

/// Vertex and index buffers representing one renderable object.
pub struct GpuMesh {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    transform_buffer: wgpu::Buffer,
    transform_bind_group: wgpu::BindGroup,
    bone_buffer: wgpu::Buffer,
    bone_bind_group: wgpu::BindGroup,
    index_count: u32,
    base_indices: Vec<u32>,
    vertex_bones: Vec<u32>,
}

impl GpuMesh {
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
            return Err(RenderError::InvalidMesh(
                "render mesh cannot be empty".into(),
            ));
        }
        if indices.len() % 3 != 0 {
            return Err(RenderError::InvalidMesh(
                "triangle-list index count must be divisible by three".into(),
            ));
        }
        if indices
            .iter()
            .any(|index| *index as usize >= vertices.len())
        {
            return Err(RenderError::InvalidMesh(
                "index buffer references a missing vertex".into(),
            ));
        }
        if vertices
            .iter()
            .any(|vertex| vertex.bone_index as usize >= MAX_SKIN_BONES)
        {
            return Err(RenderError::InvalidMesh(
                "vertex bone index exceeds renderer limit".into(),
            ));
        }
        let index_count = u32::try_from(indices.len()).map_err(|_| {
            RenderError::InvalidMesh("index buffer exceeds the 32-bit draw limit".into())
        })?;
        let vertex_bones: Vec<u32> = vertices.iter().map(|vertex| vertex.bone_index).collect();
        let base_indices = indices.to_vec();
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-vertices"),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-indices"),
            contents: bytemuck::cast_slice(indices),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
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
            vertex_buffer,
            index_buffer,
            transform_buffer,
            transform_bind_group,
            bone_buffer,
            bone_bind_group,
            index_count,
            base_indices,
            vertex_bones,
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
        self.set_skinning_matrices_with_visibility(queue, matrices, &[])
    }

    /// Uploads a skinning palette and omits triangles whose pivot is hidden.
    ///
    /// An empty visibility slice restores all source triangles. A non-empty
    /// visibility slice must have one entry per supplied bone matrix.
    ///
    /// # Errors
    /// Returns an error when the palette exceeds 128 matrices or the visibility
    /// count differs from the palette count.
    pub fn set_skinning_matrices_with_visibility(
        &self,
        queue: &wgpu::Queue,
        matrices: &[Mat4],
        visible: &[bool],
    ) -> Result<(), RenderError> {
        if matrices.len() > MAX_SKIN_BONES {
            return Err(RenderError::InvalidMesh(format!(
                "{} bone matrices exceed limit {MAX_SKIN_BONES}",
                matrices.len()
            )));
        }
        if !visible.is_empty() && visible.len() != matrices.len() {
            return Err(RenderError::InvalidMesh(format!(
                "{} visibility entries do not match {} bone matrices",
                visible.len(),
                matrices.len()
            )));
        }
        validate_skin_palette(&self.vertex_bones, matrices.len())?;
        let mut palette = [Mat4::IDENTITY.to_cols_array_2d(); MAX_SKIN_BONES];
        for (target, matrix) in palette.iter_mut().zip(matrices) {
            *target = matrix.to_cols_array_2d();
        }
        queue.write_buffer(&self.bone_buffer, 0, bytemuck::cast_slice(&palette));

        if visible.is_empty() {
            queue.write_buffer(
                &self.index_buffer,
                0,
                bytemuck::cast_slice(&self.base_indices),
            );
        } else {
            let indices = indices_for_visibility(&self.base_indices, &self.vertex_bones, visible);
            queue.write_buffer(&self.index_buffer, 0, bytemuck::cast_slice(&indices));
        }
        Ok(())
    }

    /// Replaces vertex data for a dynamic mesh such as water or animated geometry.
    ///
    /// # Errors
    /// Returns an error when the supplied vertex count differs from the allocated buffer.
    #[allow(clippy::cast_possible_truncation)]
    pub fn update_vertices(
        &self,
        queue: &wgpu::Queue,
        vertices: &[RenderVertex],
    ) -> Result<(), RenderError> {
        let expected = self.vertex_buffer.size() as usize / std::mem::size_of::<RenderVertex>();
        if vertices.len() != expected {
            return Err(RenderError::InvalidMesh(format!(
                "dynamic vertex update has {} vertices, expected {expected}",
                vertices.len()
            )));
        }
        queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(vertices));
        Ok(())
    }

    /// Returns the number of triangle indices in this mesh.
    #[must_use]
    pub const fn index_count(&self) -> u32 {
        self.index_count
    }

    pub(crate) fn vertex_buffer(&self) -> &wgpu::Buffer {
        &self.vertex_buffer
    }
    pub(crate) fn index_buffer(&self) -> &wgpu::Buffer {
        &self.index_buffer
    }
    pub(crate) fn transform_bind_group(&self) -> &wgpu::BindGroup {
        &self.transform_bind_group
    }
    pub(crate) fn bone_bind_group(&self) -> &wgpu::BindGroup {
        &self.bone_bind_group
    }
}
