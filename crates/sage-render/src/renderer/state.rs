use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use wgpu::util::DeviceExt;
use winit::{dpi::PhysicalSize, window::Window};

use sage_w3d::W3dShader;

use crate::{
    RenderError,
    pipeline::{RenderPassKind, VERTEX_ATTRIBUTES, create_depth_target},
    renderer::{CameraUniform, RendererConfig},
    texture::{GpuTexture, TextureImage},
};

mod frame;
mod materials;
mod offscreen;
mod textures;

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
    window: Option<Arc<Window>>,
    surface: Option<wgpu::Surface<'static>>,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: Option<wgpu::SurfaceConfiguration>,
    uncaptured_error: Arc<Mutex<Option<String>>>,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    _sprite_camera_buffer: wgpu::Buffer,
    sprite_camera_bind_group: wgpu::BindGroup,
    #[allow(dead_code)]
    depth_texture: wgpu::Texture,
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
    checker_texture: GpuTexture,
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
    #[allow(clippy::too_many_lines)]
    pub async fn with_config(
        window: Arc<Window>,
        options: RendererConfig,
    ) -> Result<Self, RenderError> {
        let size = window.inner_size();
        Self::create(Some(window), options, (size.width.max(1), size.height.max(1))).await
    }

    /// Creates an adapter-only renderer with no window or surface, for
    /// offscreen rendering and readback (headless tools and GPU tests).
    ///
    /// The depth target is sized `width` x `height`; render targets passed
    /// to [`Self::render_scene_to_texture`] must match that size.
    ///
    /// # Errors
    /// Returns an error if no compatible adapter or device exists.
    pub async fn new_headless(
        options: RendererConfig,
        width: u32,
        height: u32,
    ) -> Result<Self, RenderError> {
        Self::create(None, options, (width.max(1), height.max(1))).await
    }

    #[allow(clippy::too_many_lines)]
    async fn create(
        window: Option<Arc<Window>>,
        options: RendererConfig,
        fallback_size: (u32, u32),
    ) -> Result<Self, RenderError> {
        let instance = wgpu::Instance::default();
        let surface = match &window {
            Some(window) => Some(
                instance
                    .create_surface(window.clone())
                    .map_err(|error| RenderError::Surface(error.to_string()))?,
            ),
            None => None,
        };
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: if options.high_performance {
                    wgpu::PowerPreference::HighPerformance
                } else {
                    wgpu::PowerPreference::LowPower
                },
                compatible_surface: surface.as_ref(),
                force_fallback_adapter: options.force_fallback_adapter,
            })
            .await
            .ok_or(RenderError::NoAdapter)?;
        let features = adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC;
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("sage-render-device"),
                    required_features: features,
                    // Adapter limits, not Limits::default(): the scene shader
                    // binds 5 groups (camera/transform/bones/textures/material),
                    // while the default limit is only 4 bind groups.
                    required_limits: adapter.limits(),
                    memory_hints: wgpu::MemoryHints::Performance,
                },
                None,
            )
            .await
            .map_err(|error| RenderError::Device(error.to_string()))?;

        // Surface uncaptured GPU errors as RenderError::Uncaptured instead of
        // letting wgpu's default handler swallow them.
        let uncaptured_error = Arc::new(Mutex::new(None));
        {
            let sink = Arc::clone(&uncaptured_error);
            device.on_uncaptured_error(Box::new(move |error| {
                if let Ok(mut slot) = sink.lock() {
                    // Keep the first error: later validation failures (e.g.
                    // submitting an invalidated command buffer) are cascades.
                    if slot.is_none() {
                        *slot = Some(format!("{error:?}"));
                    }
                }
            }));
        }

        let config = match (&surface, &window) {
            (Some(surface), Some(window)) => {
                let size = window.inner_size();
                let mut config = surface
                    .get_default_config(&adapter, size.width.max(1), size.height.max(1))
                    .ok_or(RenderError::NoSurfaceFormat)?;
                let caps = surface.get_capabilities(&adapter);
                if options.prefer_mailbox
                    && caps.present_modes.contains(&wgpu::PresentMode::Mailbox)
                {
                    config.present_mode = wgpu::PresentMode::Mailbox;
                } else if caps.present_modes.contains(&wgpu::PresentMode::Fifo) {
                    config.present_mode = wgpu::PresentMode::Fifo;
                }
                surface.configure(&device, &config);
                Some(config)
            }
            _ => None,
        };
        let (target_width, target_height) = config
            .as_ref()
            .map_or(fallback_size, |config| (config.width, config.height));

        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sage-render-camera-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                // The fragment shader reads view_position/world_to_view too.
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let camera_uniform = CameraUniform::new();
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
        let sprite_camera_uniform = CameraUniform::new();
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
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/scene.wgsl").into()),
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
                compilation_options: wgpu::PipelineCompilationOptions::default(),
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
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config
                        .as_ref()
                        .map_or(wgpu::TextureFormat::Rgba8UnormSrgb, |config| config.format),
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let (depth_texture, depth_view) =
            create_depth_target(&device, target_width, target_height);
        let white = TextureImage::rgba8(1, 1, vec![255; 4])
            .map_err(|error| RenderError::Texture(error.to_string()))?;
        let white_texture = GpuTexture::upload(&device, &queue, &texture_layout, &white)
            .map_err(|error| RenderError::Texture(error.to_string()))?;
        // 2x2 magenta/black checker used when a referenced texture cannot be
        // resolved or decoded, so one bad texture does not fail a whole mesh.
        let checker = TextureImage::rgba8(
            2,
            2,
            vec![
                255, 0, 255, 255, 0, 0, 0, 255, //
                0, 0, 0, 255, 255, 0, 255, 255,
            ],
        )
        .map_err(|error| RenderError::Texture(error.to_string()))?;
        let checker_texture = GpuTexture::upload(&device, &queue, &texture_layout, &checker)
            .map_err(|error| RenderError::Texture(error.to_string()))?;

        Ok(Self {
            window,
            surface,
            adapter,
            device,
            queue,
            config,
            uncaptured_error,
            camera_buffer,
            camera_bind_group,
            _sprite_camera_buffer: sprite_camera_buffer,
            sprite_camera_bind_group,
            depth_texture,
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
            checker_texture,
        })
    }

    /// Resizes the swapchain and depth target after a physical window resize.
    /// No-op for headless renderers without a surface.
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        if let (Some(surface), Some(config)) = (&self.surface, &mut self.config) {
            config.width = size.width;
            config.height = size.height;
            surface.configure(&self.device, config);
        }
        let (texture, view) = create_depth_target(&self.device, size.width, size.height);
        self.depth_texture = texture;
        self.depth_view = view;
    }

    /// Returns the window whose surface is presented, if this renderer was
    /// created with one (headless renderers return `None`).
    #[must_use]
    pub fn window(&self) -> Option<&Arc<Window>> {
        self.window.as_ref()
    }

    /// Returns (and clears) the first uncaptured GPU error reported since
    /// the last call, if any.
    pub fn take_uncaptured_error(&self) -> Option<String> {
        self.uncaptured_error
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
    }

    /// Returns an error if an uncaptured GPU error has been reported.
    pub(crate) fn check_gpu_errors(&self) -> Result<(), RenderError> {
        match self.take_uncaptured_error() {
            Some(error) => Err(RenderError::Uncaptured(error)),
            None => Ok(()),
        }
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
