//! Shared render-pipeline construction and W3D material blend-state mapping.

use crate::RenderError;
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

pub(crate) const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 15] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2,
    3 => Float32x2, 4 => Float32x2, 5 => Float32x2,
    6 => Float32x4, 7 => Float32x3, 8 => Float32x3,
    9 => Float32x3, 10 => Float32x4, 11 => Uint32,
    12 => Uint32x4, 13 => Float32x4, 14 => Float32x4
];

/// Specialized GPU pass types used by the scene submission path.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderPassKind {
    /// Depth-writing world geometry.
    Opaque,
    /// Four-layer or ordinary terrain geometry.
    Terrain,
    /// Alpha blended water surface.
    Water,
    /// Projected planar shadows with depth bias.
    Shadow,
    /// Pixel-space UI and HUD quads without a depth target.
    Sprite,
}

/// Per-draw fixed-function state consumed by the fragment shader.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct MaterialUniform {
    /// Primary, texturing, alpha-test, secondary-gradient flags.
    pub flags0: [u32; 4],
    /// Stage count, detail-color, detail-alpha, post-detail-color operations.
    pub flags1: [u32; 4],
    /// Post-detail-alpha operation, pass kind, and reserved values.
    pub flags2: [u32; 4],
    /// Render time in seconds for animated texture mappers.
    pub mapper_time: [f32; 4],
}

impl MaterialUniform {
    pub(crate) fn from_shader(shader: W3dShader, stage_count: u32, pass_kind: RenderPassKind, time_seconds: f32) -> Self {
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
                u32::from(shader.post_detail_color_function),
            ],
            flags2: [u32::from(shader.post_detail_alpha_function), pass_kind as u32, 0, 0],
            mapper_time: [time_seconds, 0.0, 0.0, 0.0],
        }
    }
}

pub(crate) fn depth_compare(value: u8) -> Option<wgpu::CompareFunction> {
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

pub(crate) fn source_blend_factor(value: u8) -> Option<wgpu::BlendFactor> {
    Some(match value {
        0 => wgpu::BlendFactor::Zero,
        1 => wgpu::BlendFactor::One,
        2 => wgpu::BlendFactor::SrcAlpha,
        3 => wgpu::BlendFactor::OneMinusSrcAlpha,
        _ => return None,
    })
}

pub(crate) fn destination_blend_factor(value: u8) -> Option<wgpu::BlendFactor> {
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

pub(crate) fn create_material_pipeline_for_pass(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    state: W3dShader,
    pass_kind: RenderPassKind,
) -> Result<wgpu::RenderPipeline, RenderError> {
    let depth = depth_compare(state.depth_compare)
        .ok_or(RenderError::InvalidShaderState("unknown depth comparison value"))?;
    if state.depth_mask > 1 || state.alpha_test > 1
        || state.texturing > 1 || state.primary_gradient > 5 || state.secondary_gradient > 1
        || state.detail_color_function > 12 || state.detail_alpha_function > 3
        || state.post_detail_color_function > 12 || state.post_detail_alpha_function > 3
    {
        return Err(RenderError::InvalidShaderState("unknown W3D shader flag or detail operation"));
    }
    let source = source_blend_factor(state.source_blend)
        .ok_or(RenderError::InvalidShaderState("unknown source blend value"))?;
    let destination = destination_blend_factor(state.destination_blend)
        .ok_or(RenderError::InvalidShaderState("unknown destination blend value"))?;
    let w3d_blend = if source == wgpu::BlendFactor::One && destination == wgpu::BlendFactor::Zero {
        None
    } else {
        let component = wgpu::BlendComponent {
            src_factor: source,
            dst_factor: destination,
            operation: wgpu::BlendOperation::Add,
        };
        Some(wgpu::BlendState { color: component, alpha: component })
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
            } else { depth },
            stencil: Default::default(),
            bias: if pass_kind == RenderPassKind::Shadow {
                wgpu::DepthBiasState { constant: -2, slope_scale: -1.0, clamp: 0.0 }
            } else { Default::default() },
        })
    };
    Ok(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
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
            compilation_options: Default::default(),
            buffers: &[vertex_layout],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil,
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

#[cfg(test)]
mod shader_validation_tests {
    #[test]
    fn scene_shader_parses_and_validates_as_wgsl() {
        let source = include_str!("shaders/scene.wgsl");
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|error| panic!("W3D scene shader failed WGSL parsing: {error}"));
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        validator.validate(&module)
            .unwrap_or_else(|error| panic!("W3D scene shader failed validation: {error}"));
    }
}

#[cfg(test)]
mod w3d_enum_tests {
    use super::depth_compare;

    #[test]
    fn depth_comparison_values_match_the_pinned_w3d_enumeration() {
        assert_eq!(depth_compare(0), Some(wgpu::CompareFunction::Never));
        assert_eq!(depth_compare(1), Some(wgpu::CompareFunction::Less));
        assert_eq!(depth_compare(2), Some(wgpu::CompareFunction::Equal));
        assert_eq!(depth_compare(3), Some(wgpu::CompareFunction::LessEqual));
        assert_eq!(depth_compare(4), Some(wgpu::CompareFunction::Greater));
        assert_eq!(depth_compare(5), Some(wgpu::CompareFunction::NotEqual));
        assert_eq!(depth_compare(6), Some(wgpu::CompareFunction::GreaterEqual));
        assert_eq!(depth_compare(7), Some(wgpu::CompareFunction::Always));
        assert_eq!(depth_compare(8), None);
    }
}
