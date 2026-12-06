use super::{CameraUniform, RendererConfig};

#[test]
fn test_renderer_config_default() {
    let config = RendererConfig::default();
    assert!(config.high_performance);
    assert!(config.prefer_mailbox);
}

#[test]
fn test_camera_uniform_default() {
    let uniform = CameraUniform::new();
    assert_eq!(uniform.view_position, [0.0, 0.0, 0.0, 1.0]);
}

/// Synthetic offscreen golden test.
///
/// Ignored by default: it needs a real (or fallback) GPU adapter and must
/// not run on headless CI. Run explicitly on a developer machine with:
///
/// `cargo test -p sage-render --lib offscreen_golden_synthetic_scenes -- --ignored --nocapture`
///
/// Assertions use robust per-channel statistics (dominant channel and
/// tolerance bands) rather than byte-exact hashes, because filtering and
/// sRGB conversion vary legitimately between adapters/drivers.
#[cfg(test)]
mod offscreen_golden {
    use glam::Mat4;

    use crate::{
        GpuMesh, MeshDraw, RenderLighting, RenderScene, RenderVertex, RendererConfig,
        TextureImage, WgpuRenderer,
    };

    fn quad(renderer: &WgpuRenderer, color: [f32; 4], splat: [f32; 4]) -> GpuMesh {
        let vertex =
            |x: f32, y: f32, uv: [f32; 2]| RenderVertex {
                position: [x, y, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv,
                uv1: uv,
                uv2: uv,
                uv3: uv,
                color,
                ambient: [0.0; 3],
                emissive: [0.0; 3],
                specular: [0.0; 3],
                splat_weights: splat,
                bone_index: 0,
                mapper_codes: [0; 4],
                mapper_params0: [1.0, 1.0, 0.0, 0.0],
                mapper_params1: [1.0, 1.0, 0.0, 0.0],
                mapper_extra_params0: [1.0, 1.0, 0.0, 0.0],
                mapper_extra_params1: [1.0, 1.0, 0.0, 0.0],
                material_flags: 0,
            };
        let vertices = vec![
            vertex(-0.8, -0.8, [0.0, 0.0]),
            vertex(0.8, -0.8, [1.0, 0.0]),
            vertex(0.8, 0.8, [1.0, 1.0]),
            vertex(-0.8, 0.8, [0.0, 1.0]),
        ];
        GpuMesh::from_vertices(
            renderer.device(),
            &vertices,
            &[0, 1, 2, 0, 2, 3],
            Mat4::IDENTITY,
            renderer.transform_layout(),
            renderer.bone_layout(),
        )
        .unwrap()
    }

    fn center_average(pixels: &[u8], width: usize) -> [f64; 3] {
        let mut sum = [0f64; 3];
        let mut count = 0f64;
        for y in 6..10 {
            for x in 6..10 {
                let offset = (y * width + x) * 4;
                for channel in 0..3 {
                    sum[channel] += f64::from(pixels[offset + channel]);
                }
                count += 1.0;
            }
        }
        sum.map(|value| value / count)
    }

    fn assert_dominant(pixels: &[u8], channel: usize, label: &str) {
        let avg = center_average(pixels, 16);
        let dominant = avg[channel];
        for other in 0..3 {
            if other != channel {
                assert!(
                    dominant > avg[other] + 40.0,
                    "{label}: expected channel {channel} dominant, center avg = {avg:?}"
                );
            }
        }
        assert!(dominant > 80.0, "{label}: dominant channel too dark: {avg:?}");
    }

    #[test]
    #[ignore = "needs a GPU adapter; run explicitly on a developer machine"]
    #[allow(clippy::too_many_lines)]
    fn offscreen_golden_synthetic_scenes() {
        let mut renderer = pollster::block_on(WgpuRenderer::new_headless(
            RendererConfig::default(),
            16,
            16,
        ))
        .unwrap();
        let lighting = RenderLighting {
            direction_to_light: [0.0, 0.0, 1.0],
            directional_color: [1.0, 1.0, 1.0],
            ambient_color: [0.0; 3],
            ..Default::default()
        };
        let empty: [MeshDraw<'_>; 0] = [];

        // 1. Textured quad: solid green texture over a white vertex color.
        let green = TextureImage::rgba8(1, 1, vec![0, 255, 0, 255]).unwrap();
        let green_texture = renderer.upload_texture(&green).unwrap();
        let mesh = quad(&renderer, [1.0; 4], [0.0; 4]);
        let draws = [MeshDraw {
            mesh: &mesh,
            texture: Some(&green_texture),
            texture_set: None,
            shader: None,
            stage_count: 0,
        }];
        let target = renderer.create_render_target(16, 16, wgpu::TextureFormat::Rgba8UnormSrgb);
        renderer
            .render_scene_to_texture(
                [0.0, 0.0, 0.0, 1.0],
                &RenderScene {
                    opaque: &draws,
                    terrain: &empty,
                    shadows: &empty,
                    water: &empty,
                    sprites: &empty,
                    time_seconds: 0.0,
                    lighting,
                },
                &target,
            )
            .unwrap();
        let pixels = renderer.readback_rgba8(&target, 16, 16).unwrap();
        assert_dominant(&pixels, 1, "textured quad");

        // 2. Terrain splat: only layer 1 (green) has weight.
        let black = TextureImage::rgba8(1, 1, vec![0, 0, 0, 255]).unwrap();
        let black_texture = renderer.upload_texture(&black).unwrap();
        let splat_set = renderer.create_texture_set([
            &black_texture,
            &green_texture,
            &black_texture,
            &black_texture,
        ]);
        let splat_mesh = quad(&renderer, [1.0; 4], [0.0, 1.0, 0.0, 0.0]);
        let splat_draws = [MeshDraw {
            mesh: &splat_mesh,
            texture: None,
            texture_set: Some(&splat_set),
            shader: None,
            stage_count: 4,
        }];
        let target = renderer.create_render_target(16, 16, wgpu::TextureFormat::Rgba8UnormSrgb);
        renderer
            .render_scene_to_texture(
                [0.0, 0.0, 0.0, 1.0],
                &RenderScene {
                    opaque: &empty,
                    terrain: &splat_draws,
                    shadows: &empty,
                    water: &empty,
                    sprites: &empty,
                    time_seconds: 0.0,
                    lighting,
                },
                &target,
            )
            .unwrap();
        let pixels = renderer.readback_rgba8(&target, 16, 16).unwrap();
        assert_dominant(&pixels, 1, "terrain splat");

        // 3. Sprite pass: flat red vertex color, no lighting.
        let sprite_mesh = quad(&renderer, [1.0, 0.0, 0.0, 1.0], [0.0; 4]);
        let sprite_draws = [MeshDraw {
            mesh: &sprite_mesh,
            texture: None,
            texture_set: None,
            shader: None,
            stage_count: 0,
        }];
        let target = renderer.create_render_target(16, 16, wgpu::TextureFormat::Rgba8UnormSrgb);
        renderer
            .render_scene_to_texture(
                [0.0, 0.0, 0.0, 1.0],
                &RenderScene {
                    opaque: &empty,
                    terrain: &empty,
                    shadows: &empty,
                    water: &empty,
                    sprites: &sprite_draws,
                    time_seconds: 0.0,
                    lighting,
                },
                &target,
            )
            .unwrap();
        let pixels = renderer.readback_rgba8(&target, 16, 16).unwrap();
        assert_dominant(&pixels, 0, "sprite");
    }
}
