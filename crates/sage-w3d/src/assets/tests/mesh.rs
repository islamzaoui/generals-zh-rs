//! Mesh and material decoding fixtures.

use super::*;

#[test]
fn mesh_decodes_vertices_triangles_and_skin_bones() {
    let mut header = vec![0; 116];
    header[40..44].copy_from_slice(&1_u32.to_le_bytes());
    header[44..48].copy_from_slice(&3_u32.to_le_bytes());
    let mut vertices = Vec::new();
    for point in [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        for value in point {
            vertices.extend_from_slice(&value.to_le_bytes());
        }
    }
    let mut triangle = vec![0; 32];
    triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
    triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
    triangle[24..28].copy_from_slice(&1.0_f32.to_le_bytes());
    let mut influences = Vec::new();
    for bone in [0_u16, 1, 2] {
        influences.extend_from_slice(&bone.to_le_bytes());
        influences.extend_from_slice(&[0; 6]);
    }
    let root = container(
        0,
        vec![
            leaf(0x1f, header),
            leaf(0x002, vertices),
            leaf(0x020, triangle),
            leaf(0x00e, influences),
        ],
    );
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected")
    };
    assert_eq!(mesh.vertices.len(), 3);
    assert_eq!(mesh.vertices[1].value, [1.0, 0.0, 0.0]);
    assert_eq!(mesh.triangles[0].vertex_indices, [0, 1, 2]);
    assert_eq!(mesh.skin_influences[2].bone_index, 2);
}

#[test]
fn mesh_header_decodes_inventory_and_bounds() {
    let mut h = vec![0; 116];
    h[8..12].copy_from_slice(b"Tank");
    h[40..44].copy_from_slice(&12_u32.to_le_bytes());
    h[44..48].copy_from_slice(&24_u32.to_le_bytes());
    h[76..80].copy_from_slice(&(-1.0_f32).to_le_bytes());
    let decoded = decode_asset(&container(0, vec![leaf(0x1f, h)])).unwrap();
    let W3dAsset::Mesh(mesh) = decoded else {
        panic!("mesh expected")
    };
    assert_eq!(mesh.name, "Tank");
    assert_eq!(mesh.triangle_count, 12);
    assert_eq!(mesh.vertex_count, 24);
    assert_eq!(mesh.bounds_min[0], -1.0);
}

#[test]
fn mesh_decodes_fx_shader_technique_and_retains_constant_bytes() {
    let header = vec![0; 116];
    let mut info = vec![0; 36];
    info[..8].copy_from_slice(b"Lighting");
    info[32] = 2;
    let fx_shader = container(
        0x051,
        vec![leaf(0x052, info), leaf(0x053, vec![1, 2, 3, 4, 5])],
    );
    let root = container(
        0,
        vec![leaf(0x1f, header), container(0x050, vec![fx_shader])],
    );
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected");
    };
    assert_eq!(mesh.fx_shaders[0].name, "Lighting");
    assert_eq!(mesh.fx_shaders[0].technique, 2);
    assert_eq!(mesh.fx_shaders[0].raw_constants[0], [1, 2, 3, 4, 5]);
}

#[test]
fn mesh_decodes_vertex_materials_shaders_and_pass_indices() {
    let mut header = vec![0; 116];
    header[40..44].copy_from_slice(&1_u32.to_le_bytes());
    header[44..48].copy_from_slice(&3_u32.to_le_bytes());

    let mut material_info = Vec::new();
    for count in [1_u32, 1, 1, 1] {
        material_info.extend_from_slice(&count.to_le_bytes());
    }
    let shader = vec![3, 1, 0, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0];

    let mut material_values = vec![0; 32];
    material_values[4..7].copy_from_slice(&[10, 20, 30]);
    material_values[8..11].copy_from_slice(&[40, 50, 60]);
    material_values[12..15].copy_from_slice(&[70, 80, 90]);
    material_values[16..19].copy_from_slice(&[1, 2, 3]);
    material_values[20..24].copy_from_slice(&2.0_f32.to_le_bytes());
    material_values[24..28].copy_from_slice(&0.75_f32.to_le_bytes());
    material_values[28..32].copy_from_slice(&0.25_f32.to_le_bytes());

    let vertex_material = container(
        0x02b,
        vec![
            leaf(0x02c, b"Paint".to_vec()),
            leaf(0x02d, material_values),
            leaf(0x02e, b"UV".to_vec()),
        ],
    );
    let vertex_materials = container(0x02a, vec![vertex_material]);
    let textures = container(
        0x030,
        vec![container(0x031, vec![leaf(0x032, b"base.tga".to_vec())])],
    );

    let mut vertex_ids = Vec::new();
    for id in [0_u32, 0, 0] {
        vertex_ids.extend_from_slice(&id.to_le_bytes());
    }
    let stage = container(0x048, vec![leaf(0x049, 0_u32.to_le_bytes().to_vec())]);
    let mut stage_uvs = Vec::new();
    for [u, v] in [[0.0_f32, 0.0], [0.5, 0.5], [1.0, 1.0]] {
        stage_uvs.extend_from_slice(&u.to_le_bytes());
        stage_uvs.extend_from_slice(&v.to_le_bytes());
    }
    let mut face_uv_ids = Vec::new();
    for index in [0_u32, 1, 2] {
        face_uv_ids.extend_from_slice(&index.to_le_bytes());
    }
    let second_stage = container(
        0x048,
        vec![leaf(0x04a, stage_uvs), leaf(0x04b, face_uv_ids)],
    );
    let pass = container(
        0x038,
        vec![
            leaf(0x039, vertex_ids),
            leaf(0x03a, 0_u32.to_le_bytes().to_vec()),
            stage,
            second_stage,
        ],
    );

    let mut triangle = vec![0; 32];
    triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
    triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
    let root = container(
        0,
        vec![
            leaf(0x1f, header),
            leaf(0x002, vec![0; 36]),
            leaf(0x020, triangle),
            leaf(0x028, material_info),
            leaf(0x029, shader),
            vertex_materials,
            textures,
            pass,
        ],
    );

    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected");
    };
    assert_eq!(mesh.material_info.unwrap().pass_count, 1);
    assert_eq!(mesh.shaders[0].primary_gradient, 1);
    assert_eq!(mesh.vertex_materials[0].name, "Paint");
    let material = mesh.vertex_materials[0].info.unwrap();
    assert_eq!(material.diffuse, [40, 50, 60]);
    assert_eq!(material.opacity, 0.75);
    assert_eq!(mesh.material_passes[0].vertex_material_ids, [0, 0, 0]);
    assert_eq!(mesh.material_passes[0].shader_ids, [0]);
    assert_eq!(mesh.material_passes[0].texture_stages[0].texture_ids, [0]);
    assert_eq!(mesh.material_passes[0].texture_stages.len(), 2);
    assert_eq!(
        mesh.material_passes[0].texture_stages[1].texcoords[1],
        [0.5, 0.5]
    );
    assert_eq!(
        mesh.material_passes[0].texture_stages[1].triangle_texcoord_indices,
        [[0, 1, 2]]
    );
}

#[test]
fn mesh_decodes_tangents_binormals_shade_indices_and_user_text() {
    let mut header = vec![0; 116];
    header[44..48].copy_from_slice(&1_u32.to_le_bytes());
    let mut vector = Vec::new();
    for value in [1.0_f32, 0.0, 0.0] {
        vector.extend_from_slice(&value.to_le_bytes());
    }
    let root = container(
        0,
        vec![
            leaf(0x1f, header),
            leaf(0x002, vector.clone()),
            leaf(0x003, vector.clone()),
            leaf(0x060, vector.clone()),
            leaf(0x061, vector),
            leaf(0x022, 7_u32.to_le_bytes().to_vec()),
            leaf(0x00c, b"tank mesh notes\0".to_vec()),
        ],
    );
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected")
    };
    assert_eq!(mesh.tangents[0].value, [1.0, 0.0, 0.0]);
    assert_eq!(mesh.binormals[0].value, [1.0, 0.0, 0.0]);
    assert_eq!(mesh.vertex_shade_indices, [7]);
    assert_eq!(mesh.user_text.as_deref(), Some("tank mesh notes"));
}

#[test]
fn mesh_decodes_aab_tree_leaf_polygon_ranges() {
    let mut header = vec![0; 116];
    header[40..44].copy_from_slice(&1_u32.to_le_bytes());
    header[44..48].copy_from_slice(&3_u32.to_le_bytes());
    let mut triangle = vec![0; 32];
    triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
    triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
    let mut aab_header = vec![0; 32];
    aab_header[0..4].copy_from_slice(&1_u32.to_le_bytes());
    aab_header[4..8].copy_from_slice(&1_u32.to_le_bytes());
    let mut node = vec![0; 32];
    node[12..16].copy_from_slice(&1.0_f32.to_le_bytes());
    node[16..20].copy_from_slice(&1.0_f32.to_le_bytes());
    node[20..24].copy_from_slice(&1.0_f32.to_le_bytes());
    node[24..28].copy_from_slice(&0x8000_0000_u32.to_le_bytes());
    node[28..32].copy_from_slice(&1_u32.to_le_bytes());
    let aab = container(
        0x090,
        vec![
            leaf(0x091, aab_header),
            leaf(0x092, 0_u32.to_le_bytes().to_vec()),
            leaf(0x093, node),
        ],
    );
    let root = container(
        0,
        vec![
            leaf(0x1f, header),
            leaf(0x002, vec![0; 36]),
            leaf(0x020, triangle),
            aab,
        ],
    );
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected")
    };
    let tree = mesh.aab_tree.unwrap();
    assert_eq!(tree.node_count, 1);
    assert!(tree.nodes[0].is_leaf());
    assert_eq!(tree.polygon_indices, [0]);
}

#[test]
fn rejects_aab_tree_with_an_unreachable_cycle() {
    fn node(front_or_poly0: u32, back_or_poly_count: u32) -> Vec<u8> {
        let mut bytes = vec![0; 32];
        bytes[24..28].copy_from_slice(&front_or_poly0.to_le_bytes());
        bytes[28..32].copy_from_slice(&back_or_poly_count.to_le_bytes());
        bytes
    }

    let mut mesh_header = vec![0; 116];
    mesh_header[40..44].copy_from_slice(&3_u32.to_le_bytes());
    mesh_header[44..48].copy_from_slice(&3_u32.to_le_bytes());
    let vertices = vec![0; 36];
    let mut triangles = Vec::new();
    for _ in 0..3 {
        let mut triangle = vec![0; 32];
        triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
        triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
        triangles.extend_from_slice(&triangle);
    }

    let mut aab_header = vec![0; 32];
    aab_header[0..4].copy_from_slice(&5_u32.to_le_bytes());
    aab_header[4..8].copy_from_slice(&3_u32.to_le_bytes());
    let mut polygon_indices = Vec::new();
    for index in [0_u32, 1, 2] {
        polygon_indices.extend_from_slice(&index.to_le_bytes());
    }
    let nodes = [
        node(1, 4),
        node(0x8000_0000, 1),
        node(2, 3),
        node(0x8000_0002, 1),
        node(0x8000_0001, 1),
    ]
    .concat();
    let aab = container(
        0x090,
        vec![
            leaf(0x091, aab_header),
            leaf(0x092, polygon_indices),
            leaf(0x093, nodes),
        ],
    );
    let root = container(
        0,
        vec![
            leaf(0x01f, mesh_header),
            leaf(0x002, vertices),
            leaf(0x020, triangles),
            aab,
        ],
    );
    assert_eq!(decode_asset(&root), Err(W3dError::InvalidAabTree));
}

#[test]
fn rejects_material_ids_when_the_referenced_table_is_missing() {
    let mut header = vec![0; 116];
    header[44..48].copy_from_slice(&1_u32.to_le_bytes());
    let pass = container(0x038, vec![leaf(0x039, 0_u32.to_le_bytes().to_vec())]);
    let root = container(0, vec![leaf(0x01f, header), pass]);
    assert!(matches!(
        decode_asset(&root),
        Err(W3dError::InvalidMaterialReference { count: 0, .. })
    ));
}

fn prelit_wrapper(kind: u32, texture_name: &str) -> W3dChunk {
    let mut material_info = Vec::new();
    for count in [1_u32, 1, 1, 1] {
        material_info.extend_from_slice(&count.to_le_bytes());
    }
    let shader = vec![3, 1, 0, 0, 0, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0];
    let vertex_material = container(
        0x02b,
        vec![leaf(0x02c, b"Paint".to_vec()), leaf(0x02d, vec![0; 32])],
    );
    let textures = container(
        0x030,
        vec![container(
            0x031,
            vec![leaf(0x032, texture_name.as_bytes().to_vec())],
        )],
    );
    let mut vertex_ids = Vec::new();
    for id in [0_u32, 0, 0] {
        vertex_ids.extend_from_slice(&id.to_le_bytes());
    }
    let pass = container(
        0x038,
        vec![
            leaf(0x039, vertex_ids),
            leaf(0x03a, 0_u32.to_le_bytes().to_vec()),
        ],
    );
    container(
        kind,
        vec![
            leaf(0x028, material_info),
            leaf(0x029, shader),
            container(0x02a, vec![vertex_material]),
            textures,
            pass,
        ],
    )
}

fn prelit_mesh(attributes: u32, wrappers: Vec<W3dChunk>) -> W3dChunk {
    let mut header = vec![0; 116];
    header[4..8].copy_from_slice(&attributes.to_le_bytes());
    header[40..44].copy_from_slice(&1_u32.to_le_bytes());
    header[44..48].copy_from_slice(&3_u32.to_le_bytes());
    let mut triangle = vec![0; 32];
    triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
    triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
    let mut children = vec![
        leaf(0x1f, header),
        leaf(0x002, vec![0; 36]),
        leaf(0x020, triangle),
    ];
    children.extend(wrappers);
    container(0, children)
}

#[test]
fn mesh_unwraps_multi_pass_prelit_materials() {
    // Header flag PRELIT_LIGHTMAP_MULTI_PASS only; tables live inside 0x25.
    let root = prelit_mesh(0x0400_0000, vec![prelit_wrapper(0x025, "mp.tga")]);
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected");
    };
    assert_eq!(mesh.prelit_chunk_type, Some(0x025));
    assert_eq!(mesh.material_info.unwrap().pass_count, 1);
    assert_eq!(mesh.textures[0].name, "mp.tga");
    assert_eq!(mesh.vertex_materials[0].name, "Paint");
    assert_eq!(mesh.shaders.len(), 1);
    assert_eq!(mesh.material_passes.len(), 1);
    assert_eq!(mesh.material_passes[0].vertex_material_ids, [0, 0, 0]);
}

#[test]
fn mesh_prelit_fallback_skips_absent_multi_texture_to_multi_pass() {
    // All prelit bits set, but no 0x26 wrapper: fall through to 0x25,
    // ignoring the 0x23 unlit decoy (upstream fallthrough chain).
    let all_bits = 0x0f00_0000_u32;
    let root = prelit_mesh(
        all_bits,
        vec![
            prelit_wrapper(0x023, "unlit.tga"),
            prelit_wrapper(0x025, "mp.tga"),
        ],
    );
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected");
    };
    assert_eq!(mesh.prelit_chunk_type, Some(0x025));
    assert_eq!(mesh.textures[0].name, "mp.tga");
}

#[test]
fn mesh_prelit_prefers_multi_texture_when_flagged_and_present() {
    let root = prelit_mesh(
        0x0f00_0000,
        vec![
            prelit_wrapper(0x025, "mp.tga"),
            prelit_wrapper(0x026, "mt.tga"),
        ],
    );
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected");
    };
    assert_eq!(mesh.prelit_chunk_type, Some(0x026));
    assert_eq!(mesh.textures[0].name, "mt.tga");
}

#[test]
fn mesh_without_prelit_bits_ignores_wrappers() {
    let root = prelit_mesh(0, vec![prelit_wrapper(0x025, "mp.tga")]);
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected");
    };
    // PrelitChunkID stays 0xffffffff upstream: wrapped tables are not read.
    assert_eq!(mesh.prelit_chunk_type, None);
    assert_eq!(mesh.material_info, None);
    assert_eq!(mesh.textures.len(), 0);
}

#[test]
fn mesh_decodes_attached_snap_points() {
    let header = vec![0; 116];
    let mut points = Vec::new();
    for value in [7.0_f32, 8.0, 9.0] {
        points.extend_from_slice(&value.to_le_bytes());
    }
    let root = container(0, vec![leaf(0x1f, header), leaf(0x440, points)]);
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected")
    };
    assert_eq!(mesh.points, [[7.0, 8.0, 9.0]]);
}

#[test]
fn mesh_decodes_first_pass_uvs_and_diffuse_vertex_colors() {
    let mut header = vec![0; 116];
    header[40..44].copy_from_slice(&1_u32.to_le_bytes());
    header[44..48].copy_from_slice(&3_u32.to_le_bytes());
    let mut vertices = Vec::new();
    for point in [[0.0_f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
        for value in point {
            vertices.extend_from_slice(&value.to_le_bytes());
        }
    }
    let mut triangle = vec![0; 32];
    triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
    triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
    let mut uv_bytes = Vec::new();
    for uv in [[0.0_f32, 0.0], [1.0, 0.0], [0.0, 1.0]] {
        for value in uv {
            uv_bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    let mut face_uvs = Vec::new();
    for index in [0_u32, 1, 2] {
        face_uvs.extend_from_slice(&index.to_le_bytes());
    }
    let colors = [255_u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255].to_vec();
    let stage = container(0x48, vec![leaf(0x4a, uv_bytes), leaf(0x4b, face_uvs)]);
    let pass = container(0x38, vec![leaf(0x3b, colors), stage]);
    let root = container(
        0,
        vec![
            leaf(0x1f, header),
            leaf(0x002, vertices),
            leaf(0x020, triangle),
            pass,
        ],
    );
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected")
    };
    assert_eq!(mesh.texcoords, [[0.0, 1.0], [1.0, 1.0], [0.0, 0.0]]);
    assert_eq!(mesh.triangle_texcoord_indices[0], [0, 1, 2]);
    assert_eq!(mesh.vertex_colors[1], [0, 255, 0, 255]);
}
