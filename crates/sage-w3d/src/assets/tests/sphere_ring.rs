//! Sphere and ring decoding fixtures (micro-chunk keyframe channels).

use super::*;

fn micro_keys(records: &[Vec<u8>]) -> Vec<u8> {
    let mut data = Vec::new();
    for record in records {
        data.push(1_u8); // VARID_KEY
        data.push(u8::try_from(record.len()).unwrap());
        data.extend_from_slice(record);
    }
    data
}

fn channel(id: u32, records: &[Vec<u8>]) -> W3dChunk {
    container(id, vec![leaf(0x0315_0809, micro_keys(records))])
}

fn f32_record(values: &[f32]) -> Vec<u8> {
    let mut data = Vec::new();
    for value in values {
        data.extend_from_slice(&value.to_le_bytes());
    }
    data
}

#[test]
fn sphere_decodes_definition_and_all_keyframe_channels() {
    let mut def = vec![0; 164];
    def[0..4].copy_from_slice(&0x0001_0000_u32.to_le_bytes());
    def[8..19].copy_from_slice(b"Glow.Sphere");
    def[40..44].copy_from_slice(&1.0_f32.to_le_bytes());
    def[64..68].copy_from_slice(&2.5_f32.to_le_bytes());
    def[68..72].copy_from_slice(&1.0_f32.to_le_bytes());
    def[80..84].copy_from_slice(&0.75_f32.to_le_bytes());
    def[96..100].copy_from_slice(&0.0_f32.to_le_bytes());
    def[108..112].copy_from_slice(&1.0_f32.to_le_bytes()); // quat w
    def[112..116].copy_from_slice(&0.5_f32.to_le_bytes()); // intensity
    def[116..124].copy_from_slice(b"glow.tga");
    def[150] = 7; // shader color_mask

    let root = container(
        0x741,
        vec![
            leaf(1, def),
            channel(2, &[f32_record(&[1.0, 0.0, 0.0, 0.5])]),
            channel(3, &[f32_record(&[0.25, 1.0])]),
            channel(4, &[f32_record(&[2.0, 2.0, 2.0, 0.0])]),
            channel(5, &[f32_record(&[0.0, 0.0, 0.0, 1.0, 0.9, 1.5])]),
        ],
    );
    let W3dAsset::Sphere(sphere) = decode_asset(&root).unwrap() else {
        panic!("sphere expected")
    };
    assert_eq!(sphere.name, "Glow.Sphere");
    assert_eq!(sphere.center, [1.0, 0.0, 0.0]);
    assert_eq!(sphere.anim_duration, 2.5);
    assert_eq!(sphere.default_alpha, 0.75);
    assert_eq!(sphere.default_vector.angle, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(sphere.default_vector.intensity, 0.5);
    assert_eq!(sphere.texture_name, "glow.tga");
    assert_eq!(sphere.shader.color_mask, 7);
    assert_eq!(sphere.color_keys[0].value, [1.0, 0.0, 0.0]);
    assert_eq!(sphere.color_keys[0].time, 0.5);
    assert_eq!(sphere.alpha_keys[0].value, 0.25);
    assert_eq!(sphere.scale_keys[0].value, [2.0, 2.0, 2.0]);
    assert_eq!(sphere.vector_keys[0].value.intensity, 0.9);
    assert_eq!(sphere.vector_keys[0].time, 1.5);
}

#[test]
fn ring_decodes_definition_and_scale_channels() {
    let mut def = vec![0; 168];
    def[8..17].copy_from_slice(b"Glow.Ring");
    def[84..88].copy_from_slice(&0.5_f32.to_le_bytes());
    def[92..96].copy_from_slice(&2.0_f32.to_le_bytes());
    def[116..124].copy_from_slice(b"ring.dds");
    def[164..168].copy_from_slice(&6_i32.to_le_bytes());

    let root = container(
        0x742,
        vec![
            leaf(1, def),
            channel(4, &[f32_record(&[0.25, 0.75, 3.0])]),
            channel(5, &[f32_record(&[1.0, 1.0, 0.0])]),
        ],
    );
    let W3dAsset::Ring(ring) = decode_asset(&root).unwrap() else {
        panic!("ring expected")
    };
    assert_eq!(ring.name, "Glow.Ring");
    assert_eq!(ring.default_inner_scale, [0.5, 0.0]);
    assert_eq!(ring.default_outer_scale, [2.0, 0.0]);
    assert_eq!(ring.texture_tile_count, 6);
    assert_eq!(ring.inner_scale_keys[0].value, [0.25, 0.75]);
    assert_eq!(ring.inner_scale_keys[0].time, 3.0);
    assert_eq!(ring.outer_scale_keys[0].value, [1.0, 1.0]);
    // Absent channels decode as empty, as upstream resets them.
    assert_eq!(ring.color_keys.len(), 0);
    assert_eq!(ring.alpha_keys.len(), 0);
}

#[test]
fn sphere_rejects_truncated_key_record() {
    let mut def = vec![0; 164];
    def[8..11].copy_from_slice(b"Bad");
    // Alpha key record declares a 7-byte micro-chunk instead of 8.
    let bad_channel = container(
        3,
        vec![leaf(0x0315_0809, {
            let mut data = vec![1_u8, 7_u8];
            data.extend_from_slice(&[0; 7]);
            data
        })],
    );
    let root = container(0x741, vec![leaf(1, def), bad_channel]);
    assert!(matches!(
        decode_asset(&root),
        Err(W3dError::InvalidArraySize { child: 3, .. })
    ));
}
