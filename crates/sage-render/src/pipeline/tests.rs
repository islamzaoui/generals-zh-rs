use super::blend::{
    depth_compare, destination_blend_factor, retail_fog_function, source_blend_factor,
    validate_shader_state,
};
use super::pass::MaterialUniform;
use super::shader::{RenderLighting, RenderPassKind};
use sage_w3d::W3dShader;

#[cfg(test)]
mod shader_validation_tests {
    #[test]
    fn scene_shader_parses_and_validates_as_wgsl() {
        let source = include_str!("../shaders/scene.wgsl");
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
    use super::*;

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

        // Serialized PostDetail* bytes are dead fields (Convert_Shader
        // comments them out), so out-of-range values must not be rejected.
        invalid = shader();
        invalid.post_detail_color_function = 255;
        invalid.post_detail_alpha_function = 255;
        assert!(validate_shader_state(invalid).is_ok());
    }

    #[test]
    fn detail_functions_copy_into_post_detail_slots_ignoring_serialized_post_detail() {
        // Regression: Convert_Shader (w3d_util.cpp) copies DetailColor/
        // DetailAlpha into PostDetail* and ignores the serialized bytes.
        let mut state = shader();
        state.detail_color_function = 2;
        state.detail_alpha_function = 3;
        state.post_detail_color_function = 12;
        state.post_detail_alpha_function = 1;
        let uniform = MaterialUniform::from_shader(
            state,
            4,
            RenderPassKind::Opaque,
            0.0,
            RenderLighting::default(),
        );
        assert_eq!(uniform.flags1, [4, 2, 3, 2]);
        assert_eq!(uniform.flags2[0], 3);

        // Out-of-range serialized PostDetail* bytes (255, as found in retail
        // files) must both pass the same validation pipeline creation uses
        // and not leak into the runtime state.
        state.post_detail_color_function = 255;
        state.post_detail_alpha_function = 255;
        assert!(validate_shader_state(state).is_ok());
        let uniform = MaterialUniform::from_shader(
            state,
            3,
            RenderPassKind::Opaque,
            0.0,
            RenderLighting::default(),
        );
        assert_eq!(uniform.flags1, [3, 2, 3, 2]);
        assert_eq!(uniform.flags2[0], 3);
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
    use super::*;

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
    use super::*;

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
        let lighting = RenderLighting {
            direction_to_light: [0.0; 3],
            ..Default::default()
        };
        assert!(lighting.validate().is_err());

        let lighting = RenderLighting {
            direction_to_light: [0.0, 0.0, 1.0],
            ambient_color: [-0.1, 1.0, 1.0],
            ..Default::default()
        };
        assert!(lighting.validate().is_err());
    }

    #[test]
    fn enabled_fog_requires_an_increasing_finite_range() {
        let lighting = RenderLighting {
            fog_enabled: true,
            fog_start: 100.0,
            fog_end: 100.0,
            ..Default::default()
        };
        assert!(lighting.validate().is_err());

        let lighting = RenderLighting {
            fog_end: 500.0,
            ..lighting
        };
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
        // flags1[1..] are detail ops; flags1[3] copies detail color into the
        // post-detail slot. This fixture's detail ops are 0/0, so both the
        // detail-alpha and post-detail-alpha runtime slots are 0 even though
        // its serialized post_detail_alpha_function byte is 1.
        assert_eq!(uniform.flags1, [3, 0, 0, 0]);
        assert_eq!(
            uniform.flags2,
            [
                0,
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
