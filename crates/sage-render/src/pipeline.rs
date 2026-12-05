//! Shared render-pipeline construction and W3D material blend-state mapping.
//!
//! Fixed-function shader, blend, and fog semantics are ported from
//! `external/generals-game-code/Core/Libraries/Source/WWVegas/WW3D2/shader.cpp`.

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

pub(crate) const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 18] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x2,
    3 => Float32x2, 4 => Float32x2, 5 => Float32x2,
    6 => Float32x4, 7 => Float32x3, 8 => Float32x3,
    9 => Float32x3, 10 => Float32x4, 11 => Uint32,
    12 => Uint32x4, 13 => Float32x4, 14 => Float32x4,
    15 => Float32x4, 16 => Float32x4, 17 => Uint32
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

/// Scene lighting and fog inputs consumed by W3D material shading.
///
/// Values use linear color space. The renderer never invents a light direction
/// or fog color when the caller supplies this structure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderLighting {
    /// World-space direction pointing from a surface toward the directional light.
    pub direction_to_light: [f32; 3],
    /// Linear RGB intensity of the directional light.
    pub directional_color: [f32; 3],
    /// Linear RGB ambient illumination.
    pub ambient_color: [f32; 3],
    /// Linear RGBA fog color.
    pub fog_color: [f32; 4],
    /// Distance at which depth cue begins.
    pub fog_start: f32,
    /// Distance at which depth cue reaches full fog color.
    pub fog_end: f32,
    /// Enables depth cue for materials with W3D depth-cue attributes.
    pub fog_enabled: bool,
}

impl Default for RenderLighting {
    fn default() -> Self {
        Self {
            direction_to_light: [0.0, 0.0, 1.0],
            directional_color: [0.0; 3],
            ambient_color: [1.0; 3],
            fog_color: [0.0, 0.0, 0.0, 1.0],
            fog_start: 0.0,
            fog_end: 1.0,
            fog_enabled: false,
        }
    }
}

impl RenderLighting {
    /// Validates finite values, non-negative light intensities, and fog range.
    ///
    /// # Errors
    /// Returns an error when the direction is zero, values are non-finite,
    /// light colors are negative, or enabled fog has an invalid interval.
    pub fn validate(self) -> Result<(), RenderError> {
        let finite = self
            .direction_to_light
            .iter()
            .chain(self.directional_color.iter())
            .chain(self.ambient_color.iter())
            .chain(self.fog_color.iter())
            .all(|value| value.is_finite())
            && self.fog_start.is_finite()
            && self.fog_end.is_finite();
        let direction_length_squared = self.direction_to_light.iter().map(|v| v * v).sum::<f32>();
        if !finite
            || direction_length_squared <= 1.0e-12
            || self
                .directional_color
                .iter()
                .chain(self.ambient_color.iter())
                .any(|v| *v < 0.0)
            || (self.fog_enabled && self.fog_end <= self.fog_start)
        {
            return Err(RenderError::InvalidBatch(
                "invalid scene lighting or fog parameters".into(),
            ));
        }
        Ok(())
    }
}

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
                u32::from(shader.post_detail_color_function),
            ],
            flags2: [
                u32::from(shader.post_detail_alpha_function),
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
        // WW3D2 maps the fourth source value to D3DBLEND_DESTCOLOR.
        3 => wgpu::BlendFactor::Dst,
        _ => return None,
    })
}

pub(crate) fn destination_blend_factor(value: u8) -> Option<wgpu::BlendFactor> {
    Some(match value {
        0 => wgpu::BlendFactor::Zero,
        1 => wgpu::BlendFactor::One,
        2 => wgpu::BlendFactor::Src,
        3 => wgpu::BlendFactor::OneMinusSrc,
        4 => wgpu::BlendFactor::SrcAlpha,
        5 => wgpu::BlendFactor::OneMinusSrcAlpha,
        _ => return None,
    })
}

/// Infers WW3D2's fog mode from the source/destination blend pair.
///
/// The serialized FogFunc byte is obsolete. Runtime materials select standard,
/// fragment-scale, or white fog from these blend combinations.
pub(crate) fn retail_fog_function(shader: W3dShader) -> u8 {
    match (shader.source_blend, shader.destination_blend) {
        (0, 2) => 3,
        (1, 0) => 1,
        (1, 1 | 3) => 2,
        (2, 5) | (3, 4) => 1,
        _ => 0,
    }
}

/// Validates every fixed-function W3D shader field consumed by the renderer.
///
/// Returns an error for an enum value which cannot be represented by the pipeline
/// or scene shader.
pub(crate) fn validate_shader_state(state: W3dShader) -> Result<(), RenderError> {
    if depth_compare(state.depth_compare).is_none()
        || state.depth_mask > 1
        || state.alpha_test > 1
        || state.texturing > 1
        || state.primary_gradient > 5
        || state.secondary_gradient > 1
        || state.detail_color_function > 12
        || state.detail_alpha_function > 3
        || source_blend_factor(state.source_blend).is_none()
        || destination_blend_factor(state.destination_blend).is_none()
    {
        return Err(RenderError::InvalidShaderState(
            "unknown W3D depth, blend, gradient, or detail value",
        ));
    }
    Ok(())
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
            stencil: Default::default(),
            bias: if pass_kind == RenderPassKind::Shadow {
                wgpu::DepthBiasState {
                    constant: -2,
                    slope_scale: -1.0,
                    clamp: 0.0,
                }
            } else {
                Default::default()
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
        }),
    )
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
        validator
            .validate(&module)
            .unwrap_or_else(|error| panic!("W3D scene shader failed validation: {error}"));
    }
}

#[cfg(test)]
mod shader_state_tests {
    use super::{
        destination_blend_factor, retail_fog_function, source_blend_factor, validate_shader_state,
    };
    use sage_w3d::W3dShader;

    fn shader() -> W3dShader {
        W3dShader {
            depth_compare: 3,
            depth_mask: 1,
            // WW3D2 ignores these two serialized compatibility bytes.
            color_mask: 255,
            destination_blend: 0,
            fog_function: 255,
            primary_gradient: 1,
            secondary_gradient: 1,
            source_blend: 1,
            texturing: 1,
            detail_color_function: 2,
            detail_alpha_function: 3,
            shader_preset: 0,
            alpha_test: 0,
            post_detail_color_function: 12,
            post_detail_alpha_function: 3,
            reserved: 0,
        }
    }

    #[test]
    fn accepts_all_supported_retail_material_functions() {
        assert!(validate_shader_state(shader()).is_ok());
        // Obsolete ColorMask and FogFunc bytes do not invalidate a retail shader.
        assert_eq!(shader().color_mask, 255);
        assert_eq!(shader().fog_function, 255);
    }

    #[test]
    fn rejects_unknown_live_material_functions_but_ignores_legacy_fog_byte() {
        let mut invalid = shader();
        invalid.fog_function = 4;
        assert!(validate_shader_state(invalid).is_ok());

        invalid = shader();
        invalid.detail_color_function = 13;
        assert!(validate_shader_state(invalid).is_err());
        invalid = shader();
        invalid.detail_alpha_function = 4;
        assert!(validate_shader_state(invalid).is_err());

        // Convert_Shader maps DetailColorFunc/DetailAlphaFunc into the
        // runtime post-detail state and does not consume serialized PostDetail*.
        invalid = shader();
        invalid.post_detail_color_function = 255;
        invalid.post_detail_alpha_function = 255;
        assert!(validate_shader_state(invalid).is_ok());
    }

    #[test]
    fn source_and_destination_blends_follow_the_ww3d2_lookup_tables() {
        assert_eq!(source_blend_factor(0), Some(wgpu::BlendFactor::Zero));
        assert_eq!(source_blend_factor(1), Some(wgpu::BlendFactor::One));
        assert_eq!(source_blend_factor(2), Some(wgpu::BlendFactor::SrcAlpha));
        assert_eq!(source_blend_factor(3), Some(wgpu::BlendFactor::Dst));
        assert_eq!(source_blend_factor(4), None);
        assert_eq!(destination_blend_factor(2), Some(wgpu::BlendFactor::Src));
        assert_eq!(
            destination_blend_factor(5),
            Some(wgpu::BlendFactor::OneMinusSrcAlpha)
        );
        assert_eq!(destination_blend_factor(6), None);
        assert_eq!(destination_blend_factor(7), None);
    }

    #[test]
    fn retail_fog_is_inferred_from_blend_combinations() {
        let mut state = shader();
        state.source_blend = 0;
        state.destination_blend = 2;
        assert_eq!(retail_fog_function(state), 3);
        state.source_blend = 1;
        state.destination_blend = 0;
        assert_eq!(retail_fog_function(state), 1);
        state.destination_blend = 1;
        assert_eq!(retail_fog_function(state), 2);
        state.destination_blend = 3;
        assert_eq!(retail_fog_function(state), 2);
        state.source_blend = 2;
        state.destination_blend = 5;
        assert_eq!(retail_fog_function(state), 1);
        state.source_blend = 3;
        state.destination_blend = 4;
        assert_eq!(retail_fog_function(state), 1);
        state.source_blend = 2;
        state.destination_blend = 2;
        assert_eq!(retail_fog_function(state), 0);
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

#[cfg(test)]
mod lighting_tests {
    use super::{MaterialUniform, RenderLighting, RenderPassKind, retail_fog_function};
    use sage_w3d::W3dShader;

    fn shader() -> W3dShader {
        W3dShader {
            depth_compare: 3,
            depth_mask: 1,
            color_mask: 0,
            destination_blend: 0,
            fog_function: 0,
            primary_gradient: 1,
            secondary_gradient: 1,
            source_blend: 1,
            texturing: 1,
            detail_color_function: 0,
            detail_alpha_function: 0,
            shader_preset: 0,
            alpha_test: 0,
            post_detail_color_function: 2,
            post_detail_alpha_function: 1,
            reserved: 0,
        }
    }

    #[test]
    fn default_lighting_is_a_valid_unfogged_environment() {
        assert!(RenderLighting::default().validate().is_ok());
    }

    #[test]
    fn invalid_direction_and_negative_intensity_are_rejected() {
        let mut lighting = RenderLighting::default();
        lighting.direction_to_light = [0.0; 3];
        assert!(lighting.validate().is_err());

        lighting.direction_to_light = [0.0, 0.0, 1.0];
        lighting.ambient_color = [-0.1, 1.0, 1.0];
        assert!(lighting.validate().is_err());
    }

    #[test]
    fn enabled_fog_requires_an_increasing_finite_range() {
        let mut lighting = RenderLighting::default();
        lighting.fog_enabled = true;
        lighting.fog_start = 100.0;
        lighting.fog_end = 100.0;
        assert!(lighting.validate().is_err());

        lighting.fog_end = 500.0;
        assert!(lighting.validate().is_ok());
    }

    #[test]
    fn material_uniform_preserves_fixed_function_and_scene_parameters() {
        let lighting = RenderLighting {
            direction_to_light: [0.0, 0.0, 1.0],
            directional_color: [0.5, 0.6, 0.7],
            ambient_color: [0.1, 0.2, 0.3],
            fog_color: [0.2, 0.3, 0.4, 1.0],
            fog_start: 30.0,
            fog_end: 300.0,
            fog_enabled: true,
        };
        let uniform =
            MaterialUniform::from_shader(shader(), 3, RenderPassKind::Terrain, 12.5, lighting);
        assert_eq!(uniform.flags0, [1, 1, 0, 1]);
        assert_eq!(uniform.flags1[0], 3);
        assert_eq!(
            uniform.flags2,
            [
                1,
                RenderPassKind::Terrain as u32,
                u32::from(retail_fog_function(shader())),
                0
            ]
        );
        assert_eq!(uniform.mapper_time[0], 12.5);
        assert_eq!(uniform.light_color, [0.5, 0.6, 0.7, 1.0]);
        assert_eq!(uniform.ambient_color, [0.1, 0.2, 0.3, 1.0]);
        assert_eq!(uniform.fog_color, [0.2, 0.3, 0.4, 1.0]);
        assert_eq!(uniform.fog_range, [30.0, 300.0, 1.0, 0.0]);
    }
}
