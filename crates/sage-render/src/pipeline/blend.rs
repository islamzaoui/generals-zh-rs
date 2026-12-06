// Ported from: external/generals-game-code/Core/Libraries/Source/WWVegas/WW3D2/shader.cpp

use crate::RenderError;
use sage_w3d::W3dShader;

/// Maps a W3D depth comparison byte to a wgpu compare function.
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

/// Maps a W3D source blend byte to a wgpu blend factor.
///
/// WW3D2 maps the fourth source value to `D3DBLEND_DESTCOLOR`.
pub(crate) fn source_blend_factor(value: u8) -> Option<wgpu::BlendFactor> {
    Some(match value {
        0 => wgpu::BlendFactor::Zero,
        1 => wgpu::BlendFactor::One,
        2 => wgpu::BlendFactor::SrcAlpha,
        3 => wgpu::BlendFactor::Dst,
        _ => return None,
    })
}

/// Maps a W3D destination blend byte to a wgpu blend factor.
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
/// The serialized `FogFunc` byte is obsolete. Runtime materials select standard,
/// fragment-scale, or white fog from these blend combinations.
pub(crate) fn retail_fog_function(shader: W3dShader) -> u8 {
    match (shader.source_blend, shader.destination_blend) {
        (0, 2) => 3,
        (1, 0) | (2, 5) | (3, 4) => 1,
        (1, 1 | 3) => 2,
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
        // Serialized post-detail bytes are ignored by Convert_Shader at
        // conversion time, but a value outside the detail enums indicates a
        // corrupt/foreign shader record, so reject it at validation.
        || state.post_detail_color_function > 12
        || state.post_detail_alpha_function > 3
        || source_blend_factor(state.source_blend).is_none()
        || destination_blend_factor(state.destination_blend).is_none()
    {
        return Err(RenderError::InvalidShaderState(
            "unknown W3D depth, blend, gradient, or detail value",
        ));
    }
    Ok(())
}
