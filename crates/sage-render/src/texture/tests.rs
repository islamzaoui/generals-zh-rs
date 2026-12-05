use super::gpu::{TextureSamplerOptions, w3d_texture_sampler_options};

#[test]
fn w3d_texture_attributes_select_clamp_axes_and_mip_levels() {
    assert_eq!(
        w3d_texture_sampler_options(None),
        TextureSamplerOptions::default()
    );
    assert_eq!(
        w3d_texture_sampler_options(Some(0x0008)),
        TextureSamplerOptions {
            clamp_u: true,
            clamp_v: false,
            max_mip_levels: None,
        }
    );
    assert_eq!(
        w3d_texture_sampler_options(Some(0x0010)),
        TextureSamplerOptions {
            clamp_u: false,
            clamp_v: true,
            max_mip_levels: None,
        }
    );
    assert_eq!(
        w3d_texture_sampler_options(Some(0x0018 | 0x0040)),
        TextureSamplerOptions {
            clamp_u: true,
            clamp_v: true,
            max_mip_levels: Some(2),
        }
    );
    assert_eq!(
        w3d_texture_sampler_options(Some(0x0080)).max_mip_levels,
        Some(3)
    );
    assert_eq!(
        w3d_texture_sampler_options(Some(0x00c0)).max_mip_levels,
        Some(4)
    );
    assert_eq!(
        w3d_texture_sampler_options(Some(0x0004)).max_mip_levels,
        Some(1)
    );
    assert_eq!(
        w3d_texture_sampler_options(Some(0x1000)).max_mip_levels,
        Some(1)
    );
}
