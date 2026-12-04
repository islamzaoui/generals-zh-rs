//! HLOD, box, and particle-emitter decoding fixtures.

use super::*;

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
    let lod = container(
        0x702,
        vec![
            leaf(0x703, lod_header.clone()),
            leaf(0x704, subobject.clone()),
        ],
    );
    let aggregate_header = leaf(0x703, lod_header.clone());
    let aggregate = container(
        0x705,
        vec![aggregate_header, leaf(0x704, subobject.clone())],
    );
    let proxy = container(0x706, vec![leaf(0x704, subobject)]);
    let root = container(0x700, vec![leaf(0x701, header), lod, aggregate, proxy]);
    let W3dAsset::Hlod(hlod) = decode_asset(&root).unwrap() else {
        panic!("HLOD expected")
    };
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
    data[40..44].copy_from_slice(&[255, 128, 0, 0]);
    data[44..48].copy_from_slice(&1.0_f32.to_le_bytes());
    data[48..52].copy_from_slice(&2.0_f32.to_le_bytes());
    data[52..56].copy_from_slice(&3.0_f32.to_le_bytes());
    let decoded = decode_asset(&leaf(0x740, data)).unwrap();
    let W3dAsset::Box(box_asset) = decoded else {
        panic!("box expected")
    };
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
    properties[48..52].copy_from_slice(&0.0_f32.to_le_bytes());
    properties[52..56].copy_from_slice(&0.5_f32.to_le_bytes());
    properties[56..60].copy_from_slice(&0.0_f32.to_le_bytes());
    properties[60..64].copy_from_slice(&0.8_f32.to_le_bytes());

    let mut extra = vec![0; 40];
    extra[0..4].copy_from_slice(&1.25_f32.to_le_bytes());
    let mut user = Vec::new();
    user.extend_from_slice(&7_u32.to_le_bytes());
    user.extend_from_slice(&4_u32.to_le_bytes());
    user.extend_from_slice(b"test");
    let root = container(
        0x500,
        vec![
            leaf(0x501, header),
            leaf(0x504, info_v2),
            leaf(0x505, properties),
            leaf(0x50d, extra),
            leaf(0x502, user),
        ],
    );
    let W3dAsset::Emitter(emitter) = decode_asset(&root).unwrap() else {
        panic!("emitter expected")
    };
    assert_eq!(emitter.info_v2.unwrap().burst_size, 12);
    let props = emitter.properties.unwrap();
    assert_eq!(props.color_keys[0].color, [255, 0, 0, 255]);
    assert_eq!(props.opacity_keys[0].value, 0.5);
    assert_eq!(props.size_keys[0].value, 0.8);
    assert_eq!(emitter.extra_info.unwrap().future_start_time, 1.25);
    assert_eq!(emitter.user_data[0].string_parameter, "test");
    assert_eq!(emitter.user_data[0].string_parameter_bytes, b"test");
    assert_eq!(props.reserved, [0; 4]);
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
    rotation[12..16].copy_from_slice(&0x1234_u32.to_le_bytes());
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

    let root = container(
        0x500,
        vec![
            leaf(0x501, header),
            leaf(0x509, line),
            leaf(0x50a, rotation),
            leaf(0x50b, frame),
            leaf(0x50c, blur),
        ],
    );
    let W3dAsset::Emitter(emitter) = decode_asset(&root).unwrap() else {
        panic!("emitter expected")
    };
    assert_eq!(emitter.line_properties.unwrap().subdivision_level, 2);
    let rotation = emitter.rotation.unwrap();
    assert_eq!(rotation.keys[0].value, 1.25);
    assert_eq!(rotation.reserved, 0x1234);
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
    info[324..328].copy_from_slice(&[255, 64, 0, 255]);
    info[328..332].copy_from_slice(&[255, 255, 255, 0]);
    let root = container(0x500, vec![leaf(0x501, header), leaf(0x503, info)]);
    let W3dAsset::Emitter(emitter) = decode_asset(&root).unwrap() else {
        panic!("emitter expected")
    };
    let particle = emitter.info.unwrap();
    assert_eq!(particle.start_size, 2.5);
    assert_eq!(particle.start_color, [255, 64, 0, 255]);
    assert_eq!(particle.end_color, [255, 255, 255, 0]);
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
    assert_eq!(box_data.raw_data.len(), 76);
    let mut e = vec![0; 20];
    e[4..9].copy_from_slice(b"Smoke");
    let decoded = decode_asset(&container(0x500, vec![leaf(0x501, e)])).unwrap();
    let W3dAsset::Emitter(emitter) = decoded else {
        panic!("emitter expected")
    };
    assert_eq!(emitter.name, "Smoke");
}
