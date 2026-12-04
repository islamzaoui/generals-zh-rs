//! Shared render-pipeline construction and W3D material blend-state mapping.

use crate::{RenderError, RenderVertex};
use sage_w3d::W3dShader;

pub(crate) struct MaterialBinding {
    pub(crate) _buffer: wgpu::Buffer,
    pub(crate) bind_group: wgpu::BindGroup,
}

pub(crate) const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2,
    3 => Float32x4, 4 => Float32x3, 5 => Float32x4, 6 => Uint32
];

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

pub(crate) fn create_material_pipeline(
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

pub(crate) fn create_depth_target(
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
