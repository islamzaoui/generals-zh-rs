// Ported from: external/generals-game-code/Core/Libraries/Source/WWVegas/WW3D2/shader.cpp

use crate::{
    RenderError,
    pipeline::blend::{
        depth_compare, destination_blend_factor, retail_fog_function, source_blend_factor,
        validate_shader_state,
    },
    pipeline::shader::{RenderLighting, RenderPassKind},
};
use sage_w3d::W3dShader;

/// Creates the single-sample depth target used by the 3D scene passes.
pub(crate) fn create_depth_target(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sage-render-depth-target"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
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

pub(crate) struct MaterialBinding {
    pub(crate) _buffer: wgpu::Buffer,
    pub(crate) bind_group: wgpu::BindGroup,
}

pub(crate) const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 18] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2,
    3 => Float32x2, 4 => Float32x2, 5 => Float32x2,
    6 => Float32x4, 7 => Float32x3, 8 => Float32x3,
    9 => Float32x3, 10 => Float32x4, 11 => Uint32,
    12 => Uint32x4, 13 => Float32x4, 14 => Float32x4,
    15 => Float32x4, 16 => Float32x4, 17 => Uint32
];

/// Per-draw fixed-function state consumed by the fragment shader.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct MaterialUniform {
    /// Primary, texturing, alpha-test, secondary-gradient flags.
    pub flags0: [u32; 4],
    /// Stage count, detail-color, detail-alpha, post-detail-color operations.
    pub flags1: [u32; 4],
    /// Post-detail-alpha operation, pass kind, inferred fog mode, and reserved value.
    pub flags2: [u32; 4],
    /// Render time in seconds for animated texture mappers.
    pub mapper_time: [f32; 4],
    /// Direction toward the directional light.
    pub light_direction: [f32; 4],
    /// Linear RGB directional-light intensity.
    pub light_color: [f32; 4],
    /// Linear RGB ambient-light intensity.
    pub ambient_color: [f32; 4],
    /// Linear RGBA fog color.
    pub fog_color: [f32; 4],
    /// Fog start, end, enabled flag, and reserved value.
    pub fog_range: [f32; 4],
}

impl MaterialUniform {
    /// Converts a serialized W3D shader to the runtime fixed-function state.
    ///
    /// Mirrors `W3dUtilityClass::Convert_Shader` in
    /// `Core/Libraries/Source/WWVegas/WW3D2/w3d_util.cpp` (pinned):
    /// the serialized post-detail bytes are commented out upstream, and the
    /// detail color/alpha functions are copied into the post-detail slots
    /// consumed by stages >= 2. `COLOR_WRITE_ENABLE`/`FOG_DISABLE` are
    /// upstream-determined here by the pipeline blend and inferred fog mode.
    pub(crate) fn from_shader(
        shader: W3dShader,
        stage_count: u32,
        pass_kind: RenderPassKind,
        time_seconds: f32,
        lighting: RenderLighting,
    ) -> Self {
        Self {
            flags0: [
                u32::from(shader.primary_gradient),
                u32::from(shader.texturing),
                u32::from(shader.alpha_test),
                u32::from(shader.secondary_gradient),
            ],
            flags1: [
                stage_count.min(4),
                u32::from(shader.detail_color_function),
                u32::from(shader.detail_alpha_function),
                // Post-detail slots copy the detail functions (Convert_Shader);
                // serialized post_detail_* bytes are ignored.
                u32::from(shader.detail_color_function),
            ],
            flags2: [
                u32::from(shader.detail_alpha_function),
                pass_kind as u32,
                u32::from(retail_fog_function(shader)),
                0,
            ],
            mapper_time: [time_seconds, 0.0, 0.0, 0.0],
            light_direction: [
                lighting.direction_to_light[0],
                lighting.direction_to_light[1],
                lighting.direction_to_light[2],
                0.0,
            ],
            light_color: [
                lighting.directional_color[0],
                lighting.directional_color[1],
                lighting.directional_color[2],
                1.0,
            ],
            ambient_color: [
                lighting.ambient_color[0],
                lighting.ambient_color[1],
                lighting.ambient_color[2],
                1.0,
            ],
            fog_color: lighting.fog_color,
            fog_range: [
                lighting.fog_start,
                lighting.fog_end,
                if lighting.fog_enabled { 1.0 } else { 0.0 },
                0.0,
            ],
        }
    }
}

pub(crate) fn create_material_pipeline_for_pass(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    state: W3dShader,
    pass_kind: RenderPassKind,
) -> Result<wgpu::RenderPipeline, RenderError> {
    validate_shader_state(state)?;
    let depth = depth_compare(state.depth_compare).ok_or(RenderError::InvalidShaderState(
        "unknown depth comparison value",
    ))?;
    let source = source_blend_factor(state.source_blend).ok_or(RenderError::InvalidShaderState(
        "unknown source blend value",
    ))?;
    let destination = destination_blend_factor(state.destination_blend).ok_or(
        RenderError::InvalidShaderState("unknown destination blend value"),
    )?;

    let w3d_blend = if source == wgpu::BlendFactor::One && destination == wgpu::BlendFactor::Zero {
        None
    } else {
        let component = wgpu::BlendComponent {
            src_factor: source,
            dst_factor: destination,
            operation: wgpu::BlendOperation::Add,
        };
        Some(wgpu::BlendState {
            color: component,
            alpha: component,
        })
    };
    let alpha_blend = Some(wgpu::BlendState::ALPHA_BLENDING);
    let blend = match pass_kind {
        RenderPassKind::Water | RenderPassKind::Shadow | RenderPassKind::Sprite => alpha_blend,
        RenderPassKind::Opaque | RenderPassKind::Terrain => w3d_blend,
    };
    let vertex_layout = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<crate::RenderVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &VERTEX_ATTRIBUTES,
    };
    let depth_stencil = if pass_kind == RenderPassKind::Sprite {
        None
    } else {
        Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: state.depth_mask != 0
                && matches!(pass_kind, RenderPassKind::Opaque | RenderPassKind::Terrain),
            depth_compare: if matches!(pass_kind, RenderPassKind::Water | RenderPassKind::Shadow) {
                wgpu::CompareFunction::LessEqual
            } else {
                depth
            },
            stencil: wgpu::StencilState::default(),
            bias: if pass_kind == RenderPassKind::Shadow {
                wgpu::DepthBiasState {
                    constant: -2,
                    slope_scale: -1.0,
                    clamp: 0.0,
                }
            } else {
                wgpu::DepthBiasState::default()
            },
        })
    };
    Ok(
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(match pass_kind {
                RenderPassKind::Opaque => "sage-render-opaque-pipeline",
                RenderPassKind::Terrain => "sage-render-terrain-pipeline",
                RenderPassKind::Water => "sage-render-water-pipeline",
                RenderPassKind::Shadow => "sage-render-shadow-pipeline",
                RenderPassKind::Sprite => "sage-render-sprite-pipeline",
            }),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[vertex_layout],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        }),
    )
}
