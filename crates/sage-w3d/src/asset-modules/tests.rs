//! Typed W3D asset decoder fixtures.

use super::*;
use crate::W3dChunkHeader;

fn leaf(kind: u32, data: Vec<u8>) -> W3dChunk {
    W3dChunk {
        header: W3dChunkHeader {
            chunk_type: kind,
            chunk_size: u32::try_from(data.len()).expect("test chunk fits in u32"),
        },
        children: vec![],
        data,
    }
}
fn container(kind: u32, children: Vec<W3dChunk>) -> W3dChunk {
    W3dChunk {
        header: W3dChunkHeader {
            chunk_type: kind,
            chunk_size: 0x8000_0000,
        },
        children,
        data: vec![],
    }
}

#[test]
fn mesh_decodes_vertices_triangles_and_skin_bones() {
    let mut header = vec![0; 116];
    header[40..44].copy_from_slice(&1_u32.to_le_bytes());
    header[44..48].copy_from_slice(&3_u32.to_le_bytes());
    let mut vertices = Vec::new();
    for point in [[0.0_f32,0.0,0.0],[1.0,0.0,0.0],[0.0,1.0,0.0]] {
        for value in point { vertices.extend_from_slice(&value.to_le_bytes()); }
    }
    let mut triangle = vec![0; 32];
    triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
    triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
    triangle[24..28].copy_from_slice(&1.0_f32.to_le_bytes());
    let mut influences = Vec::new();
    for bone in [0_u16,1,2] {
        influences.extend_from_slice(&bone.to_le_bytes());
        influences.extend_from_slice(&[0;6]);
    }
    let root = container(0, vec![leaf(0x1f,header),leaf(0x002,vertices),
        leaf(0x020,triangle),leaf(0x00e,influences)]);
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else { panic!("mesh expected") };
    assert_eq!(mesh.vertices.len(),3);
    assert_eq!(mesh.vertices[1].value,[1.0,0.0,0.0]);
    assert_eq!(mesh.triangles[0].vertex_indices,[0,1,2]);
    assert_eq!(mesh.skin_influences[2].bone_index,2);
}

#[test]
fn classic_bit_channel_decodes_frame_visibility() {
    let mut channel = vec![0; 10];
    channel[0..2].copy_from_slice(&2_u16.to_le_bytes());
    channel[2..4].copy_from_slice(&4_u16.to_le_bytes());
    channel[6..8].copy_from_slice(&7_u16.to_le_bytes());
    channel[8] = 1;
    channel[9] = 0b0000_0101;
    let root = container(0x200, vec![leaf(0x203, channel)]);
    let decoded = decode_classic_bit_channels(&root).unwrap();
    assert_eq!(decoded[0].pivot, 7);
    assert_eq!(decoded[0].values, [true, false, true]);
}

#[test]
fn compressed_bit_channel_extracts_time_code_state_bit() {
    let mut channel = vec![0; 16];
    channel[0..4].copy_from_slice(&2_u32.to_le_bytes());
    channel[4..6].copy_from_slice(&3_u16.to_le_bytes());
    channel[8..12].copy_from_slice(&5_u32.to_le_bytes());
    channel[12..16].copy_from_slice(&(0x8000_0000_u32 | 9).to_le_bytes());
    let root = container(0x280, vec![leaf(0x283, channel)]);
    let decoded = decode_compressed_bit_channels(&root).unwrap();
    assert_eq!(decoded[0].pivot, 3);
    assert_eq!(decoded[0].time_codes, [5, 9]);
    assert_eq!(decoded[0].values, [false, true]);
}

#[test]
fn adaptive_delta_channel_decodes_signed_nibbles() {
    let mut channel = vec![0; 12 + 4 + 9];
    channel[0..4].copy_from_slice(&2_u32.to_le_bytes());
    channel[4..6].copy_from_slice(&3_u16.to_le_bytes());
    channel[6] = 1;
    channel[8..12].copy_from_slice(&1.0_f32.to_le_bytes());
    channel[12..16].copy_from_slice(&2.0_f32.to_le_bytes());
    channel[16] = 8;
    channel[17] = 0x01;
    let decoded = decode_adaptive_delta_channel(&channel, 0x280).unwrap();
    assert_eq!(decoded.pivot,3);
    assert_eq!(decoded.values[0],[2.0]);
    assert_eq!(decoded.values[1],[3.0]);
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
    let mut header = vec![0; 116];
    let mut info = vec![0; 68];
    info[..8].copy_from_slice(b"Lighting");
    info[64] = 2;
    let fx_shader = container(0x051, vec![
        leaf(0x052, info),
        leaf(0x053, vec![1, 2, 3, 4, 5]),
    ]);
    let root = container(0, vec![
        leaf(0x1f, header),
        container(0x050, vec![fx_shader]),
    ]);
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

    let vertex_material = container(0x02b, vec![
        leaf(0x02c, b"Paint".to_vec()),
        leaf(0x02d, material_values),
        leaf(0x02e, b"UV".to_vec()),
    ]);
    let vertex_materials = container(0x02a, vec![vertex_material]);
    let textures = container(0x030, vec![
        container(0x031, vec![leaf(0x032, b"base.tga".to_vec())]),
    ]);

    let mut vertex_ids = Vec::new();
    for id in [0_u32, 0, 0] {
        vertex_ids.extend_from_slice(&id.to_le_bytes());
    }
    let stage = container(0x048, vec![
        leaf(0x049, 0_u32.to_le_bytes().to_vec()),
    ]);
    let pass = container(0x038, vec![
        leaf(0x039, vertex_ids),
        leaf(0x03a, 0_u32.to_le_bytes().to_vec()),
        stage,
    ]);

    let mut triangle = vec![0; 32];
    triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
    triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
    let root = container(0, vec![
        leaf(0x1f, header),
        leaf(0x002, vec![0; 36]),
        leaf(0x020, triangle),
        leaf(0x028, material_info),
        leaf(0x029, shader),
        vertex_materials,
        textures,
        pass,
    ]);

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
}

#[test]
fn mesh_decodes_tangents_binormals_shade_indices_and_user_text() {
    let mut header = vec![0; 116];
    header[44..48].copy_from_slice(&1_u32.to_le_bytes());
    let mut vector = Vec::new();
    for value in [1.0_f32, 0.0, 0.0] {
        vector.extend_from_slice(&value.to_le_bytes());
    }
    let root = container(0, vec![
        leaf(0x1f, header),
        leaf(0x002, vector.clone()),
        leaf(0x003, vector.clone()),
        leaf(0x060, vector.clone()),
        leaf(0x061, vector),
        leaf(0x022, 7_u32.to_le_bytes().to_vec()),
        leaf(0x00c, b"tank mesh notes\0".to_vec()),
    ]);
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else { panic!("mesh expected") };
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
    let aab = container(0x090, vec![
        leaf(0x091, aab_header),
        leaf(0x092, 0_u32.to_le_bytes().to_vec()),
        leaf(0x093, node),
    ]);
    let root = container(0, vec![
        leaf(0x1f, header), leaf(0x002, vec![0; 36]),
        leaf(0x020, triangle), aab,
    ]);
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else { panic!("mesh expected") };
    let tree = mesh.aab_tree.unwrap();
    assert_eq!(tree.node_count, 1);
    assert!(tree.nodes[0].is_leaf());
    assert_eq!(tree.polygon_indices, [0]);
}

#[test]
fn mesh_decodes_first_pass_uvs_and_diffuse_vertex_colors() {
    let mut header = vec![0; 116];
    header[40..44].copy_from_slice(&1_u32.to_le_bytes());
    header[44..48].copy_from_slice(&3_u32.to_le_bytes());
    let mut vertices = Vec::new();
    for point in [[0.0_f32,0.0,0.0],[1.0,0.0,0.0],[0.0,1.0,0.0]] {
        for value in point { vertices.extend_from_slice(&value.to_le_bytes()); }
    }
    let mut triangle = vec![0; 32];
    triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
    triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
    let mut uv_bytes = Vec::new();
    for uv in [[0.0_f32,0.0],[1.0,0.0],[0.0,1.0]] {
        for value in uv { uv_bytes.extend_from_slice(&value.to_le_bytes()); }
    }
    let mut face_uvs = Vec::new();
    for index in [0_u32,1,2] { face_uvs.extend_from_slice(&index.to_le_bytes()); }
    let colors = [255_u8,0,0,255, 0,255,0,255, 0,0,255,255].to_vec();
    let stage = container(0x48, vec![leaf(0x4a, uv_bytes), leaf(0x4b, face_uvs)]);
    let pass = container(0x38, vec![leaf(0x3b, colors), stage]);
    let root = container(0, vec![
        leaf(0x1f, header), leaf(0x002, vertices), leaf(0x020, triangle), pass,
    ]);
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else { panic!("mesh expected") };
    assert_eq!(mesh.texcoords, [[0.0,1.0],[1.0,1.0],[0.0,0.0]]);
    assert_eq!(mesh.triangle_texcoord_indices[0], [0,1,2]);
    assert_eq!(mesh.vertex_colors[1], [0,255,0,255]);
}

#[test]
fn hlod_decodes_lod_thresholds_bone_links_and_proxy_names() {
    let mut header = vec![0; 40];
    header[0..4].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
    header[4..8].copy_from_slice(&1_u32.to_le_bytes());
    header[8..12].copy_from_slice(b"Unit");
    header[24..27].copy_from_slice(b"Rig");
    let mut lod_header = vec![0; 8];
    lod_header[0..4].copy_from_slice(&1_u32.to_le_bytes());
    lod_header[4..8].copy_from_slice(&128.0_f32.to_le_bytes());
    let mut subobject = vec![0; 36];
    subobject[0..4].copy_from_slice(&4_u32.to_le_bytes());
    subobject[4..8].copy_from_slice(b"Body");
    let lod = container(0x702, vec![leaf(0x703, lod_header), leaf(0x704, subobject.clone())]);
    let aggregate_header = leaf(0x703, lod_header.clone());
    let aggregate = container(0x705, vec![aggregate_header, leaf(0x704, subobject.clone())]);
    let proxy = container(0x706, vec![leaf(0x704, subobject)]);
    let root = container(0x700, vec![leaf(0x701, header), lod, aggregate, proxy]);
    let W3dAsset::Hlod(hlod) = decode_asset(&root).unwrap() else { panic!("HLOD expected") };
    assert_eq!(hlod.name, "Unit");
    assert_eq!(hlod.hierarchy_name, "Rig");
    assert_eq!(hlod.lods[0].max_screen_size, 128.0);
    assert_eq!(hlod.lods[0].models[0].bone_index, 4);
    assert_eq!(hlod.aggregates[0].models[0].name, "Body");
    assert_eq!(hlod.proxies[0].name, "Body");
}

#[test]
fn box_decodes_packed_rgb_and_aligned_vectors() {
    let mut data = vec![0; 68];
    data[0..4].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
    data[40..44].copy_from_slice(&[255,128,0,0]);
    data[44..48].copy_from_slice(&1.0_f32.to_le_bytes());
    data[48..52].copy_from_slice(&2.0_f32.to_le_bytes());
    data[52..56].copy_from_slice(&3.0_f32.to_le_bytes());
    let decoded = decode_asset(&leaf(0x740, data)).unwrap();
    let W3dAsset::Box(box_asset) = decoded else { panic!("box expected") };
    assert_eq!(box_asset.color, [1.0, 128.0 / 255.0, 0.0]);
    assert_eq!(box_asset.center, [1.0, 2.0, 3.0]);
}

#[test]
fn emitter_decodes_v2_properties_user_data_and_extra_info() {
    let mut header = vec![0; 20];
    header[4..8].copy_from_slice(b"Fire");
    let mut info_v2 = vec![0; 124];
    info_v2[0..4].copy_from_slice(&12_u32.to_le_bytes());
    info_v2[68..72].copy_from_slice(&2.5_f32.to_le_bytes());
    info_v2[72..76].copy_from_slice(&0.75_f32.to_le_bytes());
    info_v2[92..96].copy_from_slice(&1_u32.to_le_bytes());
    info_v2[96..100].copy_from_slice(&2_u32.to_le_bytes());

    let mut properties = vec![0; 64];
    properties[0..4].copy_from_slice(&1_u32.to_le_bytes());
    properties[4..8].copy_from_slice(&1_u32.to_le_bytes());
    properties[8..12].copy_from_slice(&1_u32.to_le_bytes());
    properties[12..16].copy_from_slice(&[255, 128, 64, 255]);
    properties[16..20].copy_from_slice(&0.2_f32.to_le_bytes());
    properties[20..24].copy_from_slice(&0.3_f32.to_le_bytes());
    properties[40..44].copy_from_slice(&0.0_f32.to_le_bytes());
    properties[44..48].copy_from_slice(&[255, 0, 0, 255]);
    properties[48..52].copy_from_slice(&0.5_f32.to_le_bytes());
    properties[56..60].copy_from_slice(&0.0_f32.to_le_bytes());
    properties[60..64].copy_from_slice(&0.8_f32.to_le_bytes());

    let mut extra = vec![0; 40];
    extra[0..4].copy_from_slice(&1.25_f32.to_le_bytes());
    let mut user = Vec::new();
    user.extend_from_slice(&7_u32.to_le_bytes());
    user.extend_from_slice(&4_u32.to_le_bytes());
    user.extend_from_slice(b"test");
    let root = container(0x500, vec![
        leaf(0x501, header),
        leaf(0x504, info_v2),
        leaf(0x505, properties),
        leaf(0x50d, extra),
        leaf(0x502, user),
    ]);
    let W3dAsset::Emitter(emitter) = decode_asset(&root).unwrap() else { panic!("emitter expected") };
    assert_eq!(emitter.info_v2.unwrap().burst_size, 12);
    let props = emitter.properties.unwrap();
    assert_eq!(props.color_keys[0].color, [255, 0, 0, 255]);
    assert_eq!(props.opacity_keys[0].value, 0.5);
    assert_eq!(props.size_keys[0].value, 0.8);
    assert_eq!(emitter.extra_info.unwrap().future_start_time, 1.25);
    assert_eq!(emitter.user_data[0].string_parameter, "test");
}

#[test]
fn emitter_decodes_line_rotation_frame_and_blur_channels() {
    let mut header = vec![0; 20];
    header[4..8].copy_from_slice(b"Line");
    let mut line = vec![0; 64];
    line[0..4].copy_from_slice(&3_u32.to_le_bytes());
    line[4..8].copy_from_slice(&2_u32.to_le_bytes());
    line[8..12].copy_from_slice(&0.5_f32.to_le_bytes());

    let mut rotation = vec![0; 24];
    rotation[0..4].copy_from_slice(&1_u32.to_le_bytes());
    rotation[4..8].copy_from_slice(&0.25_f32.to_le_bytes());
    rotation[8..12].copy_from_slice(&0.75_f32.to_le_bytes());
    rotation[16..20].copy_from_slice(&0.5_f32.to_le_bytes());
    rotation[20..24].copy_from_slice(&1.25_f32.to_le_bytes());

    let mut frame = vec![0; 24];
    frame[0..4].copy_from_slice(&1_u32.to_le_bytes());
    frame[4..8].copy_from_slice(&0.1_f32.to_le_bytes());
    frame[16..20].copy_from_slice(&0.75_f32.to_le_bytes());
    frame[20..24].copy_from_slice(&3.0_f32.to_le_bytes());

    let mut blur = vec![0; 20];
    blur[0..4].copy_from_slice(&1_u32.to_le_bytes());
    blur[4..8].copy_from_slice(&0.2_f32.to_le_bytes());
    blur[12..16].copy_from_slice(&0.5_f32.to_le_bytes());
    blur[16..20].copy_from_slice(&0.8_f32.to_le_bytes());

    let root = container(0x500, vec![
        leaf(0x501, header),
        leaf(0x509, line),
        leaf(0x50a, rotation),
        leaf(0x50b, frame),
        leaf(0x50c, blur),
    ]);
    let W3dAsset::Emitter(emitter) = decode_asset(&root).unwrap() else { panic!("emitter expected") };
    assert_eq!(emitter.line_properties.unwrap().subdivision_level, 2);
    assert_eq!(emitter.rotation.unwrap().keys[0].value, 1.25);
    assert_eq!(emitter.frame_animation.unwrap().keys[0].value, 3.0);
    assert_eq!(emitter.blur_animation.unwrap().keys[0].value, 0.8);
}

#[test]
fn emitter_decodes_version_one_particle_properties() {
    let mut header = vec![0; 20];
    header[0..4].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
    header[4..8].copy_from_slice(b"Fire");
    let mut info = vec![0; 332];
    info[260..264].copy_from_slice(&2.5_f32.to_le_bytes());
    info[264..268].copy_from_slice(&0.5_f32.to_le_bytes());
    info[324..328].copy_from_slice(&[255,64,0,255]);
    info[328..332].copy_from_slice(&[255,255,255,0]);
    let root = container(0x500, vec![leaf(0x501, header), leaf(0x503, info)]);
    let W3dAsset::Emitter(emitter) = decode_asset(&root).unwrap() else { panic!("emitter expected") };
    let particle = emitter.info.unwrap();
    assert_eq!(particle.start_size, 2.5);
    assert_eq!(particle.start_color, [255,64,0,255]);
    assert_eq!(particle.end_color, [255,255,255,0]);
}

#[test]
fn hierarchy_decodes_pivots_and_root_marker() {
    let mut h = vec![0; 36];
    h[4..7].copy_from_slice(b"Rig");
    h[20..24].copy_from_slice(&1_u32.to_le_bytes());
    let mut p = vec![0; 60];
    p[..4].copy_from_slice(b"Root");
    p[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    let decoded =
        decode_asset(&container(0x100, vec![leaf(0x101, h), leaf(0x102, p)])).unwrap();
    let W3dAsset::Hierarchy(rig) = decoded else {
        panic!("hierarchy expected")
    };
    assert_eq!(rig.pivots[0].name, "Root");
    assert_eq!(rig.pivots[0].parent_index, u32::MAX);
}

#[test]
fn rejects_pivot_count_mismatch() {
    let mut h = vec![0; 36];
    h[20..24].copy_from_slice(&2_u32.to_le_bytes());
    let root = container(0x100, vec![leaf(0x101, h), leaf(0x102, vec![0; 60])]);
    assert_eq!(decode_asset(&root), Err(W3dError::InvalidPivotData));
}

#[test]
fn animation_headers_decode_classic_and_compressed_metadata() {
    let mut h = vec![0; 44];
    h[4..8].copy_from_slice(b"Walk");
    h[20..23].copy_from_slice(b"Rig");
    h[36..40].copy_from_slice(&30_u32.to_le_bytes());
    h[40..44].copy_from_slice(&30_u32.to_le_bytes());
    let decoded = decode_asset(&container(0x200, vec![leaf(0x201, h.clone())])).unwrap();
    let W3dAsset::Animation(anim) = decoded else {
        panic!("animation expected")
    };
    assert_eq!(anim.frame_count, 30);
    assert_eq!(anim.frame_rate, 30);
    let decoded = decode_asset(&container(0x280, vec![leaf(0x281, h)])).unwrap();
    let W3dAsset::CompressedAnimation(anim) = decoded else {
        panic!("compressed animation expected")
    };
    assert_eq!(anim.frame_rate, 30);
}

#[test]
fn box_and_emitter_headers_decode() {
    let mut b = vec![0; 76];
    b[8..12].copy_from_slice(b"Box1");
    let decoded = decode_asset(&leaf(0x740, b)).unwrap();
    let W3dAsset::Box(box_data) = decoded else {
        panic!("box expected")
    };
    assert_eq!(box_data.name, "Box1");
    let mut e = vec![0; 20];
    e[4..9].copy_from_slice(b"Smoke");
    let decoded = decode_asset(&container(0x500, vec![leaf(0x501, e)])).unwrap();
    let W3dAsset::Emitter(emitter) = decoded else {
        panic!("emitter expected")
    };
    assert_eq!(emitter.name, "Smoke");
}
