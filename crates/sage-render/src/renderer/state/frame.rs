use wgpu::util::DeviceExt;

use crate::{
    RenderError,
    pipeline::{
        MaterialBinding, MaterialUniform, RenderLighting, RenderPassKind,
        create_material_pipeline_for_pass,
    },
    renderer::{CameraUniform, MeshDraw, RenderScene},
    texture::{GpuTexture, GpuTextureSet},
};

use super::{WgpuRenderer, default_w3d_shader};

impl WgpuRenderer {
    /// Renders all supplied meshes and presents the completed frame.
    ///
    /// Each mesh owns its own model transform and bone palette. If the surface
    /// is temporarily lost or outdated, it is reconfigured and this frame is skipped.
    ///
    /// # Errors
    /// Returns an error for unrecoverable surface acquisition or presentation failures.
    pub fn render(&mut self, clear: [f64; 4], draws: &[MeshDraw<'_>]) -> Result<(), RenderError> {
        let scene = RenderScene {
            opaque: draws,
            terrain: &[],
            shadows: &[],
            water: &[],
            sprites: &[],
            time_seconds: 0.0,
            lighting: RenderLighting::default(),
        };
        self.render_scene(clear, &scene)
    }

    /// Submits a frame through the specialized world, terrain, shadow, water,
    /// and sprite passes.
    ///
    /// Opaque geometry initializes color and depth. Subsequent 3D passes load
    /// the existing targets, while sprites use a color-only pass with alpha
    /// blending and no depth attachment.
    ///
    /// # Errors
    /// Returns an error for invalid W3D shader state or unrecoverable surface errors.
    ///
    /// # Panics
    /// Panics if a material pipeline requested during encoding was not created in
    /// the pipeline-preparation pass.
    #[allow(clippy::too_many_lines)]
    pub fn render_scene(
        &mut self,
        clear: [f64; 4],
        scene: &RenderScene<'_>,
    ) -> Result<(), RenderError> {
        let (surface, config) = match (&self.surface, &self.config) {
            (Some(surface), Some(config)) => (surface, config),
            _ => {
                return Err(RenderError::Surface(
                    "renderer has no presentation surface (headless); use render_scene_to_texture"
                        .into(),
                ))
            }
        };
        let frame = match surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Timeout) => return Ok(()),
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                surface.configure(&self.device, config);
                return Ok(());
            }
            Err(error) => return Err(RenderError::Surface(error.to_string())),
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let format = config.format;
        self.encode_scene(clear, scene, &view, format)?;
        frame.present();
        Ok(())
    }

    /// Encodes all scene passes into the supplied color view and submits
    /// without presenting. Shared by the surface and offscreen paths.
    #[allow(clippy::too_many_lines)]
    pub(crate) fn encode_scene(
        &mut self,
        clear: [f64; 4],
        scene: &RenderScene<'_>,
        view: &wgpu::TextureView,
        format: wgpu::TextureFormat,
    ) -> Result<(), RenderError> {
        scene.lighting.validate()?;
        if !scene.time_seconds.is_finite() || scene.time_seconds < 0.0 {
            return Err(RenderError::InvalidBatch(
                "render time must be finite and non-negative".into(),
            ));
        }
        let passes = [
            (RenderPassKind::Opaque, scene.opaque),
            (RenderPassKind::Terrain, scene.terrain),
            (RenderPassKind::Shadow, scene.shadows),
            (RenderPassKind::Water, scene.water),
            (RenderPassKind::Sprite, scene.sprites),
        ];
        let mut ordered_draws = Vec::new();
        for (kind, draws) in passes {
            for draw in draws {
                ordered_draws.push((kind, draw));
            }
        }
        for (kind, draw) in &ordered_draws {
            if let Some(shader) = draw.shader {
                let key = (shader, *kind);
                if !self.material_pipelines.contains_key(&key) {
                    let pipeline = create_material_pipeline_for_pass(
                        &self.device,
                        &self.pipeline_layout,
                        &self.shader_module,
                        format,
                        shader,
                        *kind,
                    )?;
                    self.material_pipelines.insert(key, pipeline);
                }
            } else if *kind != RenderPassKind::Opaque {
                let shader = default_w3d_shader();
                let key = (shader, *kind);
                if !self.material_pipelines.contains_key(&key) {
                    let pipeline = create_material_pipeline_for_pass(
                        &self.device,
                        &self.pipeline_layout,
                        &self.shader_module,
                        format,
                        shader,
                        *kind,
                    )?;
                    self.material_pipelines.insert(key, pipeline);
                }
            }
        }

        let material_bindings: Vec<MaterialBinding> = ordered_draws
            .iter()
            .map(|(kind, draw)| {
                let shader = draw.shader.unwrap_or_else(default_w3d_shader);
                let stage_count = if draw.stage_count == 0 && draw.texture.is_some() {
                    1
                } else {
                    draw.stage_count
                };
                let uniform = MaterialUniform::from_shader(
                    shader,
                    stage_count,
                    *kind,
                    scene.time_seconds,
                    scene.lighting,
                );
                let buffer = self
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("sage-render-material-uniform"),
                        contents: bytemuck::bytes_of(&uniform),
                        usage: wgpu::BufferUsages::UNIFORM,
                    });
                let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("sage-render-material-bind-group"),
                    layout: &self.material_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    }],
                });
                MaterialBinding {
                    _buffer: buffer,
                    bind_group,
                }
            })
            .collect();

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("sage-render-frame-encoder"),
            });
        let mut binding_index = 0_usize;
        for (kind, draws) in passes {
            if kind != RenderPassKind::Opaque && draws.is_empty() {
                continue;
            }
            let clear_color = if kind == RenderPassKind::Opaque {
                wgpu::LoadOp::Clear(wgpu::Color {
                    r: clear[0],
                    g: clear[1],
                    b: clear[2],
                    a: clear[3],
                })
            } else {
                wgpu::LoadOp::Load
            };
            let color_attachments = [Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: clear_color,
                    store: wgpu::StoreOp::Store,
                },
            })];
            let depth_attachment = if kind == RenderPassKind::Sprite {
                None
            } else {
                Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: if kind == RenderPassKind::Opaque {
                            wgpu::LoadOp::Clear(1.0)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                })
            };
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(match kind {
                        RenderPassKind::Opaque => "sage-render-opaque-pass",
                        RenderPassKind::Terrain => "sage-render-terrain-pass",
                        RenderPassKind::Shadow => "sage-render-shadow-pass",
                        RenderPassKind::Water => "sage-render-water-pass",
                        RenderPassKind::Sprite => "sage-render-sprite-pass",
                    }),
                    color_attachments: &color_attachments,
                    depth_stencil_attachment: depth_attachment,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                for draw in draws {
                    let shader = draw.shader.unwrap_or_else(default_w3d_shader);
                    let pipeline = if draw.shader.is_none() && kind == RenderPassKind::Opaque {
                        &self.mesh_pipeline
                    } else {
                        self.material_pipelines
                            .get(&(shader, kind))
                            .expect("pipeline was created before render-pass encoding")
                    };
                    pass.set_pipeline(pipeline);
                    let camera = if kind == RenderPassKind::Sprite {
                        &self.sprite_camera_bind_group
                    } else {
                        &self.camera_bind_group
                    };
                    pass.set_bind_group(0, camera, &[]);
                    pass.set_bind_group(1, draw.mesh.transform_bind_group(), &[]);
                    pass.set_bind_group(2, draw.mesh.bone_bind_group(), &[]);
                    let texture_group = draw
                        .texture_set
                        .map(GpuTextureSet::bind_group)
                        .or_else(|| draw.texture.map(GpuTexture::bind_group))
                        .unwrap_or_else(|| self.white_texture.bind_group());
                    pass.set_bind_group(3, texture_group, &[]);
                    pass.set_bind_group(4, &material_bindings[binding_index].bind_group, &[]);
                    pass.set_vertex_buffer(0, draw.mesh.vertex_buffer().slice(..));
                    pass.set_index_buffer(
                        draw.mesh.index_buffer().slice(..),
                        wgpu::IndexFormat::Uint32,
                    );
                    pass.draw_indexed(0..draw.mesh.index_count(), 0, 0..1);
                    binding_index += 1;
                }
            }
        }
        self.queue.submit(Some(encoder.finish()));
        Ok(())
    }

    /// Replaces the view-projection matrix used for all meshes in subsequent frames.
    pub fn set_view_projection(&self, matrix: glam::Mat4) {
        let data = matrix.to_cols_array_2d();
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&data));
    }

    /// Updates view-projection and eye position for environment and reflection mappers.
    ///
    /// # Errors
    /// Returns an error when the supplied camera position is non-finite.
    pub fn set_camera(
        &self,
        view_projection: glam::Mat4,
        position: glam::Vec3,
    ) -> Result<(), RenderError> {
        self.set_camera_with_view(view_projection, glam::Mat4::IDENTITY, position)
    }

    /// Updates the camera with explicit world-to-view and view-projection matrices.
    ///
    /// The view matrix is retained for camera-space WW3D2 texture mappers.
    ///
    /// # Errors
    /// Returns an error when any camera input is non-finite or the view matrix is singular.
    pub fn set_camera_with_view(
        &self,
        view_projection: glam::Mat4,
        world_to_view: glam::Mat4,
        position: glam::Vec3,
    ) -> Result<(), RenderError> {
        if !position.is_finite()
            || !view_projection.is_finite()
            || !world_to_view.is_finite()
            || world_to_view.determinant().abs() <= f32::EPSILON
        {
            return Err(RenderError::InvalidBatch(
                "camera matrices and position must be finite and the view matrix invertible".into(),
            ));
        }
        let uniform = CameraUniform {
            view_projection: view_projection.to_cols_array_2d(),
            view_position: [position.x, position.y, position.z, 1.0],
            world_to_view: world_to_view.to_cols_array_2d(),
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&uniform));
        Ok(())
    }
}
