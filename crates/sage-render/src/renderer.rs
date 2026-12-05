//! Cross-platform wgpu surface, device, depth buffer, and scene pass.

use std::{collections::HashMap, sync::Arc};

use wgpu::util::DeviceExt;
use winit::{dpi::PhysicalSize, window::Window};

use sage_w3d::W3dShader;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CameraUniform {
    view_projection: [[f32; 4]; 4],
    view_position: [f32; 4],
    world_to_view: [[f32; 4]; 4],
}

use crate::pipeline::{
    MaterialBinding, MaterialUniform, RenderLighting, RenderPassKind, VERTEX_ATTRIBUTES,
    create_depth_target, create_material_pipeline_for_pass,
};

use crate::{
    RenderError,
    mesh::{GpuMaterialBatch, GpuMesh},
    texture::{GpuTexture, GpuTextureSet, TextureImage},
};

/// Adapter selection and presentation preferences.
#[derive(Debug, Clone, Copy)]
pub struct RendererConfig {
    /// Prefer a high-performance GPU adapter where available.
    pub high_performance: bool,
    /// Prefer mailbox presentation when supported.
    pub prefer_mailbox: bool,
}
impl Default for RendererConfig {
    fn default() -> Self {
        Self {
            high_performance: true,
            prefer_mailbox: true,
        }
    }
}

/// One GPU mesh and optional albedo texture to draw.
pub struct MeshDraw<'a> {
    /// Geometry to submit.
    pub mesh: &'a GpuMesh,
    /// Albedo texture, or the renderer white texture when absent.
    pub texture: Option<&'a GpuTexture>,
    /// Optional four-layer texture set used by terrain splatting.
    pub texture_set: Option<&'a GpuTextureSet>,
    /// Optional decoded W3D fixed-function shader state.
    pub shader: Option<W3dShader>,
    /// Number of active W3D texture stages (zero selects the default single-texture path).
    pub stage_count: u32,
}

/// Ordered world and effect queues submitted in one frame.
pub struct RenderScene<'a> {
    /// Opaque world meshes, rendered first.
    pub opaque: &'a [MeshDraw<'a>],
    /// Terrain meshes, rendered after opaque geometry.
    pub terrain: &'a [MeshDraw<'a>],
    /// Projected planar shadow geometry.
    pub shadows: &'a [MeshDraw<'a>],
    /// Alpha-blended water surfaces.
    pub water: &'a [MeshDraw<'a>],
    /// Pixel-space HUD and sprite geometry, rendered without depth testing.
    pub sprites: &'a [MeshDraw<'a>],
    /// Deterministic animation clock in seconds for texture mappers and material effects.
    pub time_seconds: f32,
    /// Scene illumination and optional fog applied to W3D vertex materials.
    pub lighting: RenderLighting,
}

fn default_w3d_shader() -> W3dShader {
    W3dShader {
        depth_compare: 3,
        depth_mask: 1,
        color_mask: 1,
        destination_blend: 0,
        fog_function: 0,
        primary_gradient: 1,
        secondary_gradient: 0,
        source_blend: 1,
        texturing: 1,
        detail_color_function: 0,
        detail_alpha_function: 0,
        shader_preset: 0,
        alpha_test: 0,
        post_detail_color_function: 0,
        post_detail_alpha_function: 0,
        reserved: 0,
    }
}

/// Owns a device, swapchain, depth target, and scene pipelines.
pub struct WgpuRenderer {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    _sprite_camera_buffer: wgpu::Buffer,
    sprite_camera_bind_group: wgpu::BindGroup,
    _depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    transform_layout: wgpu::BindGroupLayout,
    bone_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    shader_module: wgpu::ShaderModule,
    mesh_pipeline: wgpu::RenderPipeline,
    material_pipelines: HashMap<(W3dShader, RenderPassKind), wgpu::RenderPipeline>,
    white_texture: GpuTexture,
}
impl WgpuRenderer {
    /// Creates a GPU adapter, device, surface, depth target, and scene pipeline.
    ///
    /// The surface owns a cloned window handle. The platform default wgpu
    /// backends select DX12/Vulkan on Windows and Metal/Vulkan on Apple/Linux.
    ///
    /// # Errors
    /// Returns an error if a surface-compatible adapter or device is unavailable.
    pub async fn new(window: Arc<Window>) -> Result<Self, RenderError> {
        Self::with_config(window, RendererConfig::default()).await
    }

    /// Creates a renderer with explicit adapter and presentation preferences.
    ///
    /// # Errors
    /// Returns an error if no compatible adapter, surface format, or device exists.
    pub async fn with_config(
        window: Arc<Window>,
        options: RendererConfig,
    ) -> Result<Self, RenderError> {
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window.clone())
            .map_err(|error| RenderError::Surface(error.to_string()))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: if options.high_performance {
                    wgpu::PowerPreference::HighPerformance
                } else {
                    wgpu::PowerPreference::LowPower
                },
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or(RenderError::NoAdapter)?;
        let features = adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC;
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("sage-render-device"),
                    required_features: features,
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::Performance,
                },
                None,
            )
            .await
            .map_err(|error| RenderError::Device(error.to_string()))?;

        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or(RenderError::NoSurfaceFormat)?;
        let caps = surface.get_capabilities(&adapter);
        if options.prefer_mailbox && caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            config.present_mode = wgpu::PresentMode::Mailbox;
        } else if caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
            config.present_mode = wgpu::PresentMode::Fifo;
        }
        surface.configure(&device, &config);

        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sage-render-camera-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let camera_uniform = CameraUniform {
            view_projection: glam::Mat4::IDENTITY.to_cols_array_2d(),
            view_position: [0.0, 0.0, 0.0, 1.0],
            world_to_view: glam::Mat4::IDENTITY.to_cols_array_2d(),
        };
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-camera-buffer"),
            contents: bytemuck::bytes_of(&camera_uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sage-render-camera-bind-group"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });
        // Sprite geometry is already transformed into clip space by its
        // pixel-space orthographic model matrix; it must not inherit the
        // world camera view/projection.
        let sprite_camera_uniform = CameraUniform {
            view_projection: glam::Mat4::IDENTITY.to_cols_array_2d(),
            view_position: [0.0, 0.0, 0.0, 1.0],
            world_to_view: glam::Mat4::IDENTITY.to_cols_array_2d(),
        };
        let sprite_camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-sprite-camera-buffer"),
            contents: bytemuck::bytes_of(&sprite_camera_uniform),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let sprite_camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sage-render-sprite-camera-bind-group"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: sprite_camera_buffer.as_entire_binding(),
            }],
        });
        let transform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sage-render-transform-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bone_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sage-render-bone-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sage-render-texture-layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sage-render-material-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sage-render-scene-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/scene.wgsl").into()),
        });
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<crate::RenderVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX_ATTRIBUTES,
        };
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sage-render-pipeline-layout"),
            bind_group_layouts: &[
                &camera_layout,
                &transform_layout,
                &bone_layout,
                &texture_layout,
                &material_layout,
            ],
            push_constant_ranges: &[],
        });
        let mesh_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sage-render-mesh-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[vertex_layout],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    // The default W3D material uses One/Zero blending, so the
                    // generic opaque path must not alpha-blend its output.
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let (depth_texture, depth_view) = create_depth_target(&device, config.width, config.height);
        let white = TextureImage::rgba8(1, 1, vec![255; 4])
            .map_err(|error| RenderError::Texture(error.to_string()))?;
        let white_texture = GpuTexture::upload(&device, &queue, &texture_layout, &white)
            .map_err(|error| RenderError::Texture(error.to_string()))?;

        Ok(Self {
            window,
            surface,
            adapter,
            device,
            queue,
            config,
            camera_buffer,
            camera_bind_group,
            _sprite_camera_buffer: sprite_camera_buffer,
            sprite_camera_bind_group,
            _depth_texture: depth_texture,
            depth_view,
            transform_layout,
            bone_layout,
            texture_layout,
            material_layout,
            pipeline_layout,
            shader_module: shader,
            mesh_pipeline,
            material_pipelines: HashMap::new(),
            white_texture,
        })
    }

    /// Resizes the swapchain and depth target after a physical window resize.
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
        let (texture, view) = create_depth_target(&self.device, size.width, size.height);
        self._depth_texture = texture;
        self.depth_view = view;
    }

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
    pub fn render_scene(
        &mut self,
        clear: [f64; 4],
        scene: &RenderScene<'_>,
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
                        self.config.format,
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
                        self.config.format,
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

        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Timeout) => return Ok(()),
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            Err(error) => return Err(RenderError::Surface(error.to_string())),
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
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
                view: &view,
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
        frame.present();
        Ok(())
    }

    /// Creates a GPU texture from decoded TGA or DDS data.
    ///
    /// # Errors
    /// Returns an error when texture data or GPU format support is invalid.
    pub fn upload_texture(&self, image: &TextureImage) -> Result<GpuTexture, RenderError> {
        GpuTexture::upload(&self.device, &self.queue, &self.texture_layout, image)
            .map_err(|error| RenderError::Texture(error.to_string()))
    }

    /// Uploads a W3D texture and applies its serialized address/mipmap attributes.
    ///
    /// # Errors
    /// Returns an error for malformed mip data or unavailable GPU format support.
    pub fn upload_w3d_texture(
        &self,
        image: &TextureImage,
        attributes: Option<u16>,
    ) -> Result<GpuTexture, RenderError> {
        GpuTexture::upload_with_w3d_attributes(
            &self.device,
            &self.queue,
            &self.texture_layout,
            image,
            attributes,
        )
        .map_err(|error| RenderError::Texture(error.to_string()))
    }

    /// Creates a bind group that maps four uploaded textures to the terrain splat channels.
    ///
    /// # Errors
    /// Returns an error only if wgpu validation rejects the bind group.
    pub fn create_texture_set(&self, layers: [&GpuTexture; 4]) -> GpuTextureSet {
        GpuTextureSet::new(&self.device, &self.texture_layout, layers)
    }

    /// Returns the renderer-owned opaque white fallback texture.
    #[must_use]
    pub fn white_texture(&self) -> &GpuTexture {
        &self.white_texture
    }

    /// Draws W3D material batches and resolves each batch's texture name from an uploaded texture cache.
    ///
    /// Batches without a texture name or without a cache entry use the renderer's white texture.
    ///
    /// # Errors
    /// Returns an error if the surface or material shader state cannot be rendered.
    /// Uploads all W3D geometry and material bindings for the selected pass.
    ///
    /// # Errors
    /// Returns an error when the requested pass is missing or references invalid
    /// geometry, texture coordinates, shader state, or skinning data.
    pub fn upload_mesh_material_pass_batches(
        &self,
        mesh: &sage_w3d::W3dMesh,
        pass_index: usize,
    ) -> Result<Vec<GpuMaterialBatch>, RenderError> {
        GpuMesh::from_w3d_full_material_pass_batches(
            &self.device,
            mesh,
            pass_index,
            &self.transform_layout,
            &self.bone_layout,
        )
    }

    /// Draws W3D material batches in the opaque world pass.
    ///
    /// # Errors
    /// Returns an error if the surface or material state cannot be rendered.
    pub fn render_material_batches(
        &mut self,
        clear: [f64; 4],
        batches: &[GpuMaterialBatch],
        texture_cache: &HashMap<String, GpuTexture>,
    ) -> Result<(), RenderError> {
        self.render_material_batches_in_pass(
            clear,
            batches,
            texture_cache,
            RenderPassKind::Opaque,
            0.0,
        )
    }

    /// Draws W3D material batches in the selected specialized scene pass.
    ///
    /// Each W3D texture stage resolves independently from the uploaded texture cache;
    /// absent names use the white fallback texture. The frame clock drives animated
    /// W3D texture mappers.
    ///
    /// # Errors
    /// Returns an error for invalid time, unsupported shader state, or surface failure.
    pub fn render_material_batches_in_pass(
        &mut self,
        clear: [f64; 4],
        batches: &[GpuMaterialBatch],
        texture_cache: &HashMap<String, GpuTexture>,
        pass_kind: RenderPassKind,
        time_seconds: f32,
    ) -> Result<(), RenderError> {
        self.render_material_batches_in_pass_with_lighting(
            clear,
            batches,
            texture_cache,
            pass_kind,
            time_seconds,
            RenderLighting::default(),
        )
    }

    /// Draws a W3D material pass with caller-supplied scene lighting and fog.
    ///
    /// # Errors
    /// Returns an error for invalid lighting, frame time, shader state, or surface failure.
    pub fn render_material_batches_in_pass_with_lighting(
        &mut self,
        clear: [f64; 4],
        batches: &[GpuMaterialBatch],
        texture_cache: &HashMap<String, GpuTexture>,
        pass_kind: RenderPassKind,
        time_seconds: f32,
        lighting: RenderLighting,
    ) -> Result<(), RenderError> {
        let texture_sets: Vec<GpuTextureSet> = batches
            .iter()
            .map(|batch| {
                let layers: [&GpuTexture; 4] = std::array::from_fn(|stage_index| {
                    batch
                        .texture_stage_names
                        .get(stage_index)
                        .and_then(Option::as_ref)
                        .and_then(|name| texture_cache.get(name))
                        .unwrap_or(&self.white_texture)
                });
                self.create_texture_set(layers)
            })
            .collect();
        let draws: Vec<MeshDraw<'_>> = batches
            .iter()
            .zip(&texture_sets)
            .map(|(batch, texture_set)| MeshDraw {
                mesh: &batch.mesh,
                texture: None,
                texture_set: Some(texture_set),
                shader: batch.shader,
                stage_count: batch.stage_count,
            })
            .collect();
        let empty: [MeshDraw<'_>; 0] = [];
        let scene = match pass_kind {
            RenderPassKind::Opaque => RenderScene {
                opaque: &draws,
                terrain: &empty,
                shadows: &empty,
                water: &empty,
                sprites: &empty,
                time_seconds,
                lighting,
            },
            RenderPassKind::Terrain => RenderScene {
                opaque: &empty,
                terrain: &draws,
                shadows: &empty,
                water: &empty,
                sprites: &empty,
                time_seconds,
                lighting: RenderLighting::default(),
            },
            RenderPassKind::Shadow => RenderScene {
                opaque: &empty,
                terrain: &empty,
                shadows: &draws,
                water: &empty,
                sprites: &empty,
                time_seconds,
                lighting: RenderLighting::default(),
            },
            RenderPassKind::Water => RenderScene {
                opaque: &empty,
                terrain: &empty,
                shadows: &empty,
                water: &draws,
                sprites: &empty,
                time_seconds,
                lighting: RenderLighting::default(),
            },
            RenderPassKind::Sprite => RenderScene {
                opaque: &empty,
                terrain: &empty,
                shadows: &empty,
                water: &empty,
                sprites: &draws,
                time_seconds,
                lighting: RenderLighting::default(),
            },
        };
        self.render_scene(clear, &scene)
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

    /// Returns the window whose surface is presented.
    #[must_use]
    pub fn window(&self) -> &Arc<Window> {
        &self.window
    }
    /// Returns the active GPU adapter description.
    #[must_use]
    pub fn adapter_info(&self) -> wgpu::AdapterInfo {
        self.adapter.get_info()
    }
    /// Returns the logical device.
    #[must_use]
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }
    /// Returns the submission queue.
    #[must_use]
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }
    /// Returns the transform buffer layout for custom uploaders.
    #[must_use]
    pub fn transform_layout(&self) -> &wgpu::BindGroupLayout {
        &self.transform_layout
    }
    /// Returns the skin palette layout for custom uploaders.
    #[must_use]
    pub fn bone_layout(&self) -> &wgpu::BindGroupLayout {
        &self.bone_layout
    }
}
