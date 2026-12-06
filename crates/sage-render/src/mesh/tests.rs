//! Tests for W3D mesh buffer limits.

use super::vertex::{MAX_SKIN_BONES, MAX_W3D_TEXTURE_STAGES, validate_w3d_texture_stage_count};

#[test]
fn pinned_ww3d2_limits_are_preserved() {
    assert_eq!(MAX_SKIN_BONES, 128);
    assert_eq!(MAX_W3D_TEXTURE_STAGES, 2);
    assert!(validate_w3d_texture_stage_count(2).is_ok());
    assert!(validate_w3d_texture_stage_count(3).is_err());
}

/// `from_w3d_full_material_pass_batches` grouping over a synthetic mesh:
/// two triangles with different shader IDs must land in separate batches.
/// Needs a GPU adapter, so it is ignored by default (run with `--ignored`).
#[test]
#[ignore = "needs a GPU adapter; run explicitly on a developer machine"]
#[allow(clippy::too_many_lines)]
fn from_w3d_groups_triangles_by_shader() {
    use sage_w3d::{
        W3dMaterialPass, W3dMesh, W3dShader, W3dTriangle, W3dVertex, W3dVertexMaterial,
    };

    fn shader() -> W3dShader {
        W3dShader {
            depth_compare: 3,
            depth_mask: 1,
            color_mask: 0,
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
    let mesh = W3dMesh {
        version: 1,
        attributes: 0,
        prelit_chunk_type: None,
        name: "synthetic".into(),
        container_name: String::new(),
        triangle_count: 2,
        vertex_count: 4,
        material_count: 1,
        damage_stage_count: 0,
        sort_level: 0,
        prelit_version: 0,
        vertex_channels: 0,
        face_channels: 0,
        bounds_min: [0.0; 3],
        bounds_max: [1.0; 3],
        sphere_center: [0.0; 3],
        sphere_radius: 1.0,
        vertices: vec![
            W3dVertex { value: [0.0, 0.0, 0.0] },
            W3dVertex { value: [1.0, 0.0, 0.0] },
            W3dVertex { value: [1.0, 1.0, 0.0] },
            W3dVertex { value: [0.0, 1.0, 0.0] },
        ],
        normals: Vec::new(),
        tangents: Vec::new(),
        binormals: Vec::new(),
        vertex_shade_indices: Vec::new(),
        user_text: None,
        points: Vec::new(),
        triangles: vec![
            W3dTriangle {
                vertex_indices: [0, 1, 2],
                attributes: 0,
                normal: [0.0, 0.0, 1.0],
                distance: 0.0,
            },
            W3dTriangle {
                vertex_indices: [0, 2, 3],
                attributes: 0,
                normal: [0.0, 0.0, 1.0],
                distance: 0.0,
            },
        ],
        aab_tree: None,
        texcoords: Vec::new(),
        triangle_texcoord_indices: Vec::new(),
        vertex_colors: Vec::new(),
        preset_vertex_colors: Vec::new(),
        per_triangle_material_ids: Vec::new(),
        skin_influences: Vec::new(),
        material_info: None,
        shaders: vec![shader(), shader()],
        fx_shaders: Vec::new(),
        vertex_materials: vec![W3dVertexMaterial {
            name: "mat".into(),
            info: None,
            mapper_args0: None,
            mapper_args1: None,
        }],
        material_passes: vec![W3dMaterialPass {
            vertex_material_ids: vec![0],
            shader_ids: vec![0, 1],
            fx_shader_ids: Vec::new(),
            diffuse_colors: Vec::new(),
            diffuse_illumination: Vec::new(),
            specular_colors: Vec::new(),
            texture_stages: Vec::new(),
        }],
        textures: Vec::new(),
        vertex_material_names: Vec::new(),
        chunks: Vec::new(),
    };

    let renderer = pollster::block_on(crate::WgpuRenderer::new_headless(
        crate::RendererConfig::default(),
        16,
        16,
    ))
    .unwrap();
    let batches = crate::GpuMesh::from_w3d_full_material_pass_batches(
        renderer.device(),
        &mesh,
        0,
        renderer.transform_layout(),
        renderer.bone_layout(),
    )
    .unwrap();
    assert_eq!(batches.len(), 2);
    let mut shader_ids: Vec<Option<u32>> =
        batches.iter().map(|batch| batch.shader_id).collect();
    shader_ids.sort();
    assert_eq!(shader_ids, vec![Some(0), Some(1)]);
    assert!(batches.iter().all(|batch| batch.mesh.index_count() == 3));
}
