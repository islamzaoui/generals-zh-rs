//! Cross-platform wgpu surface, device, depth buffer, and scene pass.

use std::{collections::HashMap, sync::Arc};

use wgpu::util::DeviceExt;
use winit::{dpi::PhysicalSize, window::Window};

use sage_w3d::W3dShader;

use crate::{
    mesh::{GpuMaterialBatch, GpuMesh},
    texture::{GpuTexture, GpuTextureSet, TextureImage},
    RenderError,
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
    fn default() -> Self { Self { high_performance: true, prefer_mailbox: true } }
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
}

/// Owns a device, swapchain, depth target, and base 3D render pipeline.
pub struct WgpuRenderer {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    _depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    transform_layout: wgpu::BindGroupLayout,
    bone_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    shader_module: wgpu::ShaderModule,
    mesh_pipeline: wgpu::RenderPipeline,
    material_pipelines: HashMap<W3dShader, wgpu::RenderPipeline>,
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
        let surface = instance.create_surface(window.clone())
            .map_err(|error| RenderError::Surface(error.to_string()))?;
        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: if options.high_performance {
                wgpu::PowerPreference::HighPerformance
            } else {
                wgpu::PowerPreference::LowPower
            },
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }).await.ok_or(RenderError::NoAdapter)?;
        let features = adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC;
        let (device, queue) = adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("sage-render-device"),
                required_features: features,
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ).await.map_err(|error| RenderError::Device(error.to_string()))?;

        let size = window.inner_size();
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1))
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
        let camera_matrix = glam::Mat4::IDENTITY.to_cols_array_2d();
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sage-render-camera-buffer"),
            contents: bytemuck::bytes_of(&camera_matrix),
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
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry { binding: 4, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 5, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry { binding: 6, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 7, visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sage-render-material-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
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
            bind_group_layouts: &[&camera_layout, &transform_layout, &bone_layout, &texture_layout, &material_layout],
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
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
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
            window, surface, adapter, device, queue, config, camera_buffer, camera_bind_group,
            _depth_texture: depth_texture, depth_view, transform_layout, bone_layout,
            texture_layout, material_layout, pipeline_layout, shader_module: shader,
            mesh_pipeline, material_pipelines: HashMap::new(), white_texture,
        })
    }

    /// Resizes the swapchain and depth target after a physical window resize.
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 { return; }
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
        for draw in draws {
            if let Some(shader) = draw.shader {
                if !self.material_pipelines.contains_key(&shader) {
                    let pipeline = create_material_pipeline(
                        &self.device, &self.pipeline_layout, &self.shader_module,
                        self.config.format, shader,
                    )?;
                    self.material_pipelines.insert(shader, pipeline);
                }
            }
        }
        let material_bindings: Vec<MaterialBinding> = draws.iter().map(|draw| {
            let flags = draw.shader.map_or([1_u32, 1, 0, 0], |shader| [
                u32::from(shader.primary_gradient),
                u32::from(shader.texturing),
                u32::from(shader.alpha_test),
                u32::from(shader.secondary_gradient),
            ]);
            let buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("sage-render-material-uniform"),
                contents: bytemuck::cast_slice(&flags),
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
            MaterialBinding { _buffer: buffer, bind_group }
        }).collect();

        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Timeout) => return Ok(()),
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            Err(error) => return Err(RenderError::Surface(error.to_string())),
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("sage-render-frame-encoder"),
        });
        let color_attachments = [Some(wgpu::RenderPassColorAttachment {
            view: &view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: clear[0], g: clear[1], b: clear[2], a: clear[3],
                }),
                store: wgpu::StoreOp::Store,
            },
        })];
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sage-render-scene-pass"),
                color_attachments: &color_attachments,
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            for (draw, material) in draws.iter().zip(&material_bindings) {
                let pipeline = draw.shader.and_then(|shader| self.material_pipelines.get(&shader))
                    .unwrap_or(&self.mesh_pipeline);
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_bind_group(1, draw.mesh.transform_bind_group(), &[]);
                pass.set_bind_group(2, draw.mesh.bone_bind_group(), &[]);
                let texture_group = draw.texture_set.map(GpuTextureSet::bind_group)
                    .or_else(|| draw.texture.map(GpuTexture::bind_group))
                    .unwrap_or_else(|| self.white_texture.bind_group());
                pass.set_bind_group(3, texture_group, &[]);
                pass.set_bind_group(4, &material.bind_group, &[]);
                pass.set_vertex_buffer(0, draw.mesh.vertex_buffer().slice(..));
                pass.set_index_buffer(draw.mesh.index_buffer().slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..draw.mesh.index_count(), 0, 0..1);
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

    /// Creates a bind group that maps four uploaded textures to the terrain splat channels.
    ///
    /// # Errors
    /// Returns an error only if wgpu validation rejects the bind group.
    pub fn create_texture_set(&self, layers: [&GpuTexture; 4]) -> GpuTextureSet {
        GpuTextureSet::new(&self.device, &self.texture_layout, layers)
    }

    /// Draws W3D material batches and resolves each batch's texture name from an uploaded texture cache.
    ///
    /// Batches without a texture name or without a cache entry use the renderer's white texture.
    ///
    /// # Errors
    /// Returns an error if the surface or material shader state cannot be rendered.
    pub fn render_material_batches(
        &mut self,
        clear: [f64; 4],
        batches: &[GpuMaterialBatch],
        texture_cache: &HashMap<String, GpuTexture>,
    ) -> Result<(), RenderError> {
        let draws: Vec<MeshDraw<'_>> = batches.iter().map(|batch| MeshDraw {
            mesh: &batch.mesh,
            texture: batch.texture_name.as_ref().and_then(|name| texture_cache.get(name)),
            texture_set: None,
            shader: batch.shader,
        }).collect();
        self.render(clear, &draws)
    }

    /// Uploads W3D geometry using this renderer's buffer layouts.
    ///
    /// # Errors
    /// Returns an error when W3D geometry cannot be uploaded.
    pub fn upload_mesh(&self, mesh: &sage_w3d::W3dMesh) -> Result<GpuMesh, RenderError> {
        GpuMesh::from_w3d(&self.device, mesh, &self.transform_layout, &self.bone_layout)
    }

    /// Uploads one set of GPU mesh batches for a selected W3D material pass and texture stage.
    ///
    /// Each returned batch carries its shader and texture table IDs so the game
    /// client can resolve the corresponding GPU resources before submitting draws.
    ///
    /// # Errors
    /// Returns an error if the pass/stage is absent or the geometry is invalid.
    pub fn upload_mesh_material_batches(
        &self,
        mesh: &sage_w3d::W3dMesh,
        pass_index: usize,
        stage_index: usize,
    ) -> Result<Vec<GpuMaterialBatch>, RenderError> {
        GpuMesh::from_w3d_material_batches(
            &self.device,
            mesh,
            pass_index,
            stage_index,
            &self.transform_layout,
            &self.bone_layout,
        )
    }

    /// Replaces the view-projection matrix used for all meshes in subsequent frames.
    pub fn set_view_projection(&self, matrix: glam::Mat4) {
        let data = matrix.to_cols_array_2d();
        self.queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&data));
    }

    /// Returns the window whose surface is presented.
    #[must_use]
    pub fn window(&self) -> &Arc<Window> { &self.window }
    /// Returns the active GPU adapter description.
    #[must_use]
    pub fn adapter_info(&self) -> wgpu::AdapterInfo { self.adapter.get_info() }
    /// Returns the logical device.
    #[must_use]
    pub fn device(&self) -> &wgpu::Device { &self.device }
    /// Returns the submission queue.
    #[must_use]
    pub fn queue(&self) -> &wgpu::Queue { &self.queue }
    /// Returns the transform buffer layout for custom uploaders.
    #[must_use]
    pub fn transform_layout(&self) -> &wgpu::BindGroupLayout { &self.transform_layout }
    /// Returns the skin palette layout for custom uploaders.
    #[must_use]
    pub fn bone_layout(&self) -> &wgpu::BindGroupLayout { &self.bone_layout }
}


struct MaterialBinding {
    _buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2,
    3 => Float32x4, 4 => Float32x3, 5 => Float32x4, 6 => Uint32
];

fn depth_compare(value: u8) -> Option<wgpu::CompareFunction> {
    Some(match value {
        0 => wgpu::CompareFunction::Never,
        1 => wgpu::CompareFunction::Less,
        2 => wgpu::CompareFunction::Equal,
        3 => wgpu::CompareFunction::LessEqual,
        4 => wgpu::CompareFunction::Greater,
        5 => wgpu::CompareFunction::NotEqual,
        6 => wgpu::CompareFunction::GreaterEqual,
        7 => wgpu::CompareFunction::Always,
        _ => return None,
    })
}

fn source_blend_factor(value: u8) -> Option<wgpu::BlendFactor> {
    Some(match value {
        0 => wgpu::BlendFactor::Zero,
        1 => wgpu::BlendFactor::One,
        2 => wgpu::BlendFactor::SrcAlpha,
        3 => wgpu::BlendFactor::OneMinusSrcAlpha,
        _ => return None,
    })
}

fn destination_blend_factor(value: u8) -> Option<wgpu::BlendFactor> {
    Some(match value {
        0 => wgpu::BlendFactor::Zero,
        1 => wgpu::BlendFactor::One,
        2 | 6 => wgpu::BlendFactor::Src,
        3 => wgpu::BlendFactor::OneMinusSrc,
        4 => wgpu::BlendFactor::SrcAlpha,
        5 => wgpu::BlendFactor::OneMinusSrcAlpha,
        _ => return None,
    })
}

fn create_material_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    state: W3dShader,
) -> Result<wgpu::RenderPipeline, RenderError> {
    let depth = depth_compare(state.depth_compare)
        .ok_or(RenderError::InvalidShaderState("unknown depth comparison value"))?;
    if state.depth_mask > 1 || state.alpha_test > 1
        || state.texturing > 1 || state.primary_gradient > 5 || state.secondary_gradient > 1
    {
        return Err(RenderError::InvalidShaderState("unknown W3D shader flag value"));
    }
    let source = source_blend_factor(state.source_blend)
        .ok_or(RenderError::InvalidShaderState("unknown source blend value"))?;
    let destination = destination_blend_factor(state.destination_blend)
        .ok_or(RenderError::InvalidShaderState("unknown destination blend value"))?;
    let blend = if source == wgpu::BlendFactor::One && destination == wgpu::BlendFactor::Zero {
        None
    } else {
        let component = wgpu::BlendComponent {
            src_factor: source,
            dst_factor: destination,
            operation: wgpu::BlendOperation::Add,
        };
        Some(wgpu::BlendState { color: component, alpha: component })
    };
    let vertex_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<crate::RenderVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &VERTEX_ATTRIBUTES,
    };
    Ok(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sage-render-w3d-material-pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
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
            depth_write_enabled: state.depth_mask != 0,
            depth_compare: depth,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    }))
}

fn create_depth_target(
    device: &wgpu::Device, width: u32, height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sage-render-depth-target"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}
