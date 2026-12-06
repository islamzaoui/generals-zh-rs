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
fn aggregate_decodes_header_base_model_subobjects_and_class_info() {
    let mut header = vec![0; 20];
    header[0..4].copy_from_slice(&0x0001_0003_u32.to_le_bytes());
    header[4..9].copy_from_slice(b"TankA");

    let mut info = vec![0; 36 + 64];
    info[..9].copy_from_slice(b"BaseModel");
    info[32..36].copy_from_slice(&1_u32.to_le_bytes());
    info[36..42].copy_from_slice(b"Turret");
    info[36 + 32..36 + 32 + 11].copy_from_slice(b"bone_turret");

    let mut replacer = vec![0; 4 + 1492];
    replacer[0..4].copy_from_slice(&1_u32.to_le_bytes());
    replacer[4..9].copy_from_slice(b"MeshA");
    replacer[4 + 480..4 + 480 + 5].copy_from_slice(b"BoneA");
    replacer[4 + 960..4 + 960 + 7].copy_from_slice(b"old.tga");
    replacer[4 + 1220..4 + 1220 + 7].copy_from_slice(b"new.tga");
    let params = 4 + 1480;
    replacer[params..params + 2].copy_from_slice(&5_u16.to_le_bytes());
    replacer[params + 2..params + 4].copy_from_slice(&2_u16.to_le_bytes());
    replacer[params + 4..params + 8].copy_from_slice(&4_u32.to_le_bytes());
    replacer[params + 8..params + 12].copy_from_slice(&30.0_f32.to_le_bytes());

    let mut class_info = vec![0; 20];
    class_info[0..4].copy_from_slice(&0x1234_u32.to_le_bytes());
    class_info[4..8].copy_from_slice(&1_u32.to_le_bytes());
    class_info[8..12].copy_from_slice(&7_u32.to_le_bytes());

    let root = container(
        0x600,
        vec![
            leaf(0x601, header),
            leaf(0x602, info),
            leaf(0x603, replacer),
            leaf(0x604, class_info),
        ],
    );
    let W3dAsset::Aggregate(aggregate) = decode_asset(&root).unwrap() else {
        panic!("aggregate expected")
    };
    assert_eq!(aggregate.version, 0x0001_0003);
    assert_eq!(aggregate.name, "TankA");
    assert_eq!(aggregate.base_model_name, "BaseModel");
    assert_eq!(aggregate.subobjects[0].name, "Turret");
    assert_eq!(aggregate.subobjects[0].bone_name, "bone_turret");
    let replacer = &aggregate.texture_replacers[0];
    assert_eq!(replacer.mesh_path[0], "MeshA");
    assert_eq!(replacer.bone_path[0], "BoneA");
    assert_eq!(replacer.old_texture_name, "old.tga");
    assert_eq!(replacer.new_texture_name, "new.tga");
    assert_eq!(replacer.texture_params.frame_count, 4);
    assert_eq!(replacer.texture_params.frame_rate, 30.0);
    let class_info = aggregate.class_info.unwrap();
    assert_eq!(class_info.original_class_id, 0x1234);
    assert_eq!(class_info.flags, 1);
    assert_eq!(class_info.reserved, [7, 0, 0]);
}

#[test]
fn aggregate_rejects_subobject_count_mismatch() {
    let mut header = vec![0; 20];
    header[4..7].copy_from_slice(b"Agg");
    let mut info = vec![0; 36];
    info[32..36].copy_from_slice(&2_u32.to_le_bytes());
    let root = container(0x600, vec![leaf(0x601, header), leaf(0x602, info)]);
    assert!(matches!(
        decode_asset(&root),
        Err(W3dError::InvalidArraySize { child: 0x602, .. })
    ));
}

#[test]
fn collection_decodes_names_placeholder_transform_and_points() {
    let mut header = vec![0; 32];
    header[0..4].copy_from_slice(&0x0004_0002_u32.to_le_bytes());
    header[4..8].copy_from_slice(b"Base");
    header[20..24].copy_from_slice(&2_u32.to_le_bytes());

    let placed = |label: &[u8], tx: f32| {
        let mut data = vec![0; 56 + label.len()];
        data[0..4].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
        data[4..8].copy_from_slice(&tx.to_le_bytes());
        data[52..56].copy_from_slice(&u32::try_from(label.len()).unwrap().to_le_bytes());
        data[56..].copy_from_slice(label);
        data
    };
    let mut points = Vec::new();
    for value in [1.0_f32, 2.0, 3.0] {
        points.extend_from_slice(&value.to_le_bytes());
    }

    let root = container(
        0x420,
        vec![
            leaf(0x421, header),
            leaf(0x422, b"Base.Body\0".to_vec()),
            leaf(0x422, b"Base.Turret\0".to_vec()),
            leaf(0x423, placed(b"ProxyOne", 9.0)),
            leaf(0x424, placed(b"other.w3d", 5.0)),
            leaf(0x440, points),
        ],
    );
    let W3dAsset::Collection(collection) = decode_asset(&root).unwrap() else {
        panic!("collection expected")
    };
    assert_eq!(collection.name, "Base");
    assert_eq!(collection.render_object_count, 2);
    assert_eq!(collection.object_names, ["Base.Body", "Base.Turret"]);
    assert_eq!(collection.placeholders[0].name, "ProxyOne");
    assert_eq!(collection.placeholders[0].transform[0][0], 9.0);
    assert_eq!(collection.transforms[0].name, "other.w3d");
    assert_eq!(collection.points, [[1.0, 2.0, 3.0]]);
}

#[test]
fn points_decodes_bare_vector_array_and_truncates_partial_record() {
    // Upstream SnapPointsClass uses integer division for the count, so a
    // trailing partial record is dropped rather than an error.
    let mut data = Vec::new();
    for value in [1.0_f32, 2.0, 3.0, -4.0, 0.5, 0.0] {
        data.extend_from_slice(&value.to_le_bytes());
    }
    let mut with_partial = data.clone();
    with_partial.push(0xff);
    let W3dAsset::Points(points) = decode_asset(&leaf(0x440, with_partial)).unwrap() else {
        panic!("points expected")
    };
    assert_eq!(points, [[1.0, 2.0, 3.0], [-4.0, 0.5, 0.0]]);
    let W3dAsset::Points(points) = decode_asset(&leaf(0x440, data)).unwrap() else {
        panic!("points expected")
    };
    assert_eq!(points.len(), 2);
}

#[test]
fn null_object_decodes_version_attributes_pad_and_name() {
    let mut data = vec![0; 48];
    data[0..4].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
    data[4..8].copy_from_slice(&0x20_u32.to_le_bytes());
    data[8..12].copy_from_slice(&9_u32.to_le_bytes());
    data[16..25].copy_from_slice(b"HideAtLOD");
    let W3dAsset::NullObject(null) = decode_asset(&leaf(0x750, data)).unwrap() else {
        panic!("null object expected")
    };
    assert_eq!(null.version, 0x0001_0000);
    assert_eq!(null.attributes, 0x20);
    assert_eq!(null.pad, [9, 0]);
    assert_eq!(null.name, "HideAtLOD");
    assert!(matches!(
        decode_asset(&leaf(0x750, vec![0; 47])),
        Err(W3dError::InvalidHeaderSize { child: 0x750, .. })
    ));
}

#[test]
fn dazzle_decodes_name_and_type_strings() {
    let root = container(
        0x900,
        vec![
            leaf(0x901, b"Light.SunDazzle\0".to_vec()),
            leaf(0x902, b"SmallLensflare\0".to_vec()),
        ],
    );
    let W3dAsset::Dazzle(dazzle) = decode_asset(&root).unwrap() else {
        panic!("dazzle expected")
    };
    assert_eq!(dazzle.name, "Light.SunDazzle");
    assert_eq!(dazzle.type_name, "SmallLensflare");
    // Missing strings default to empty, mirroring upstream unset fields.
    let W3dAsset::Dazzle(empty) = decode_asset(&container(0x900, vec![])).unwrap() else {
        panic!("dazzle expected")
    };
    assert_eq!(empty.name, "");
    assert_eq!(empty.type_name, "");
}

#[test]
fn hmodel_decodes_connections_in_order_with_pre30_pivot_fixup() {
    fn hmodel_header(version: u32) -> Vec<u8> {
        let mut header = vec![0; 40];
        header[0..4].copy_from_slice(&version.to_le_bytes());
        header[4..9].copy_from_slice(b"TankH");
        header[20..24].copy_from_slice(b"RigH");
        header[36..38].copy_from_slice(&2_u16.to_le_bytes());
        header
    }
    fn connection(name: &str, pivot: u16) -> Vec<u8> {
        let mut data = vec![0; 18];
        data[..name.len()].copy_from_slice(name.as_bytes());
        data[16..18].copy_from_slice(&pivot.to_le_bytes());
        data
    }
    let root = container(
        0x300,
        vec![
            leaf(0x301, hmodel_header(0x0004_0002)),
            leaf(0x302, connection("Body", 3)),
            leaf(0x303, connection("BodyCol", 0)),
            leaf(0x304, connection("BodySkin", 3)),
        ],
    );
    let W3dAsset::HModel(model) = decode_asset(&root).unwrap() else {
        panic!("hmodel expected")
    };
    assert_eq!(model.name, "TankH");
    assert_eq!(model.hierarchy_name, "RigH");
    assert_eq!(model.num_connections, 2);
    assert_eq!(
        model
            .connections
            .iter()
            .map(|c| (c.chunk_type, c.pivot_index))
            .collect::<Vec<_>>(),
        [(0x302, 3), (0x303, 0), (0x304, 3)]
    );
    assert_eq!(model.connections[0].name, "Body");

    // Pre-3.0: stored pivot + 1, and 0xFFFF (pre-3.0 "no pivot") becomes 0.
    let root = container(
        0x300,
        vec![
            leaf(0x301, hmodel_header(0x0002_0000)),
            leaf(0x302, connection("Body", 4)),
            leaf(0x302, connection("Root", u16::MAX)),
        ],
    );
    let W3dAsset::HModel(model) = decode_asset(&root).unwrap() else {
        panic!("hmodel expected")
    };
    assert_eq!(model.connections[0].pivot_index, 5);
    assert_eq!(model.connections[1].pivot_index, 0);
}

#[test]
fn lod_model_decodes_header_and_distance_entries() {
    let mut header = vec![0; 24];
    header[0..4].copy_from_slice(&0x0004_0002_u32.to_le_bytes());
    header[4..9].copy_from_slice(b"TankL");
    header[20..22].copy_from_slice(&2_u16.to_le_bytes());
    let lod = |name: &str, min: f32, max: f32| {
        let mut data = vec![0; 40];
        data[..name.len()].copy_from_slice(name.as_bytes());
        data[32..36].copy_from_slice(&min.to_le_bytes());
        data[36..40].copy_from_slice(&max.to_le_bytes());
        leaf(0x402, data)
    };
    let root = container(
        0x400,
        vec![
            leaf(0x401, header),
            lod("TankL.High", 0.0, 80.0),
            lod("TankL.Low", 80.0, 200.0),
        ],
    );
    let W3dAsset::LodModel(model) = decode_asset(&root).unwrap() else {
        panic!("lod model expected")
    };
    assert_eq!(model.name, "TankL");
    assert_eq!(model.num_lods, 2);
    assert_eq!(model.lods[0].name, "TankL.High");
    assert_eq!(model.lods[0].min_distance, 0.0);
    assert_eq!(model.lods[1].max_distance, 200.0);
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
