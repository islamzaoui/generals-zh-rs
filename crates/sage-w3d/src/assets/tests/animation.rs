//! Hierarchy and animation decoding fixtures.

use super::*;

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
fn classic_vector_channel_decodes_frame_range_and_values() {
    let mut channel = vec![0; 20];
    channel[0..2].copy_from_slice(&1_u16.to_le_bytes());
    channel[2..4].copy_from_slice(&2_u16.to_le_bytes());
    channel[4..6].copy_from_slice(&1_u16.to_le_bytes());
    channel[6..8].copy_from_slice(&0_u16.to_le_bytes());
    channel[8..10].copy_from_slice(&4_u16.to_le_bytes());
    channel[12..16].copy_from_slice(&2.0_f32.to_le_bytes());
    channel[16..20].copy_from_slice(&4.0_f32.to_le_bytes());
    let root = container(0x200, vec![leaf(0x202, channel)]);
    let decoded = super::super::animation::decode_classic_channels(&root).unwrap();
    assert_eq!(decoded[0].first_frame, 1);
    assert_eq!(decoded[0].last_frame, 2);
    assert_eq!(decoded[0].pivot, 4);
    assert_eq!(decoded[0].values, [vec![2.0], vec![4.0]]);
}

#[test]
fn compressed_bit_channel_rejects_unsorted_time_codes() {
    let mut channel = vec![0; 16];
    channel[0..4].copy_from_slice(&2_u32.to_le_bytes());
    channel[8..12].copy_from_slice(&9_u32.to_le_bytes());
    channel[12..16].copy_from_slice(&5_u32.to_le_bytes());
    let root = container(0x280, vec![leaf(0x283, channel)]);
    assert!(matches!(
        decode_compressed_bit_channels(&root),
        Err(W3dError::InvalidArraySize { child: 0x283, .. })
    ));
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
fn time_coded_vector_channel_separates_binary_motion_flag_from_frame_time() {
    let mut channel = vec![0; 16];
    channel[0..4].copy_from_slice(&1_u32.to_le_bytes());
    channel[4..6].copy_from_slice(&2_u16.to_le_bytes());
    channel[6] = 1;
    channel[7] = 3;
    channel[8..12].copy_from_slice(&(0x8000_0000_u32 | 7).to_le_bytes());
    channel[12..16].copy_from_slice(&2.5_f32.to_le_bytes());
    let decoded = super::super::animation::decode_time_coded_channel(&channel, 0x280).unwrap();
    assert_eq!(decoded.time_codes, [7]);
    assert_eq!(decoded.binary_movement, [true]);
    assert_eq!(decoded.values, [vec![2.5]]);
}

#[test]
fn time_coded_vector_channel_retains_step_flag_on_second_sample() {
    let mut channel = vec![0; 24];
    channel[0..4].copy_from_slice(&2_u32.to_le_bytes());
    channel[4..6].copy_from_slice(&1_u16.to_le_bytes());
    channel[6] = 1;
    channel[7] = 7;
    channel[8..12].copy_from_slice(&0_u32.to_le_bytes());
    channel[12..16].copy_from_slice(&2.0_f32.to_le_bytes());
    channel[16..20].copy_from_slice(&(0x8000_0000_u32 | 0x000a).to_le_bytes());
    channel[20..24].copy_from_slice(&3.5_f32.to_le_bytes());
    let decoded = super::super::animation::decode_time_coded_channel(&channel, 0x280).unwrap();
    assert_eq!(decoded.time_codes, [0, 10]);
    assert_eq!(decoded.binary_movement, [false, true]);
    assert_eq!(decoded.values, [vec![2.0], vec![3.5]]);
}

#[test]
fn adaptive_delta_channel_spans_multiple_sixteen_sample_packets() {
    let mut channel = vec![0; 12 + 4 + 2 * 9];
    channel[0..4].copy_from_slice(&18_u32.to_le_bytes());
    channel[6] = 1;
    channel[7] = 11;
    channel[8..12].copy_from_slice(&1.0_f32.to_le_bytes());
    channel[12..16].copy_from_slice(&0.0_f32.to_le_bytes());
    channel[16] = 8;
    channel[17..25].fill(0x11);
    channel[25] = 8;
    channel[26] = 0x02;
    let decoded = decode_adaptive_delta_channel(&channel, 0x280).unwrap();
    assert_eq!(decoded.values.len(), 18);
    assert_eq!(decoded.values[16], [16.0]);
    assert_eq!(decoded.values[17], [18.0]);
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
    assert_eq!(decoded.pivot, 3);
    assert_eq!(decoded.values[0], [2.0]);
    assert_eq!(decoded.values[1], [3.0]);
}

#[test]
fn hierarchy_decodes_pivots_and_root_marker() {
    let mut h = vec![0; 36];
    h[4..7].copy_from_slice(b"Rig");
    h[20..24].copy_from_slice(&1_u32.to_le_bytes());
    let mut p = vec![0; 60];
    p[..4].copy_from_slice(b"Root");
    p[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    let decoded = decode_asset(&container(0x100, vec![leaf(0x101, h), leaf(0x102, p)])).unwrap();
    let W3dAsset::Hierarchy(rig) = decoded else {
        panic!("hierarchy expected")
    };
    assert_eq!(rig.pivots[0].name, "Root");
    assert_eq!(rig.pivots[0].parent_index, u32::MAX);
}

#[test]
fn hierarchy_decodes_pivot_fixup_matrices_and_retains_unknown_chunks() {
    let mut h = vec![0; 36];
    h[20..24].copy_from_slice(&1_u32.to_le_bytes());
    let mut pivot = vec![0; 60];
    pivot[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut fixup = vec![0; 48];
    fixup[0..4].copy_from_slice(&1.0_f32.to_le_bytes());
    fixup[16..20].copy_from_slice(&2.0_f32.to_le_bytes());
    let root = container(
        0x100,
        vec![
            leaf(0x101, h),
            leaf(0x102, pivot),
            leaf(0x103, fixup),
            leaf(0xdead, vec![1, 2, 3]),
        ],
    );
    let W3dAsset::Hierarchy(rig) = decode_asset(&root).unwrap() else {
        panic!("hierarchy expected")
    };
    assert_eq!(rig.pivot_fixups.len(), 1);
    assert_eq!(rig.pivot_fixups[0][0][0], 1.0);
    assert_eq!(rig.pivot_fixups[0][1][1], 2.0);
    assert_eq!(rig.chunks.len(), 4);
}

#[test]
fn rejects_hierarchy_parent_cycles() {
    let mut h = vec![0; 36];
    h[20..24].copy_from_slice(&2_u32.to_le_bytes());
    let mut pivots = vec![0; 120];
    pivots[16..20].copy_from_slice(&1_u32.to_le_bytes());
    pivots[60 + 16..60 + 20].copy_from_slice(&0_u32.to_le_bytes());
    let root = container(0x100, vec![leaf(0x101, h), leaf(0x102, pivots)]);
    assert_eq!(decode_asset(&root), Err(W3dError::InvalidPivotData));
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
fn morph_animation_decodes_header_channels_and_pivot_map() {
    let mut header = vec![0; 48];
    header[4..8].copy_from_slice(b"Talk");
    header[20..23].copy_from_slice(b"Rig");
    header[36..40].copy_from_slice(&90_u32.to_le_bytes());
    header[40..44].copy_from_slice(&30.0_f32.to_le_bytes());
    header[44..48].copy_from_slice(&1_u32.to_le_bytes());
    let mut keys = Vec::new();
    for (morph, pose) in [(0_u32, 0_u32), (10, 5), (20, 5)] {
        keys.extend_from_slice(&morph.to_le_bytes());
        keys.extend_from_slice(&pose.to_le_bytes());
    }
    let mut pivots = Vec::new();
    for pivot_channel in [0_u32, 0, 0] {
        pivots.extend_from_slice(&pivot_channel.to_le_bytes());
    }
    let channel = container(
        0x2c2,
        vec![leaf(0x2c3, b"FacePoses\0".to_vec()), leaf(0x2c4, keys)],
    );
    let root = container(
        0x2c0,
        vec![leaf(0x2c1, header), channel, leaf(0x2c5, pivots)],
    );
    let W3dAsset::MorphAnimation(morph) = decode_asset(&root).unwrap() else {
        panic!("morph animation expected")
    };
    assert_eq!(morph.name, "Talk");
    assert_eq!(morph.hierarchy_name, "Rig");
    assert_eq!(morph.frame_count, 90);
    assert_eq!(morph.frame_rate, 30.0);
    assert_eq!(morph.channel_count, 1);
    assert_eq!(morph.channels[0].pose_name, "FacePoses");
    assert_eq!(morph.channels[0].keys.len(), 3);
    assert_eq!(morph.channels[0].keys[1].morph_frame, 10);
    assert_eq!(morph.channels[0].keys[1].pose_frame, 5);
    assert_eq!(morph.pivot_channels, [0, 0, 0]);
}

#[test]
fn adaptive_filter_matches_golden_values() {
    // Golden values for the deterministic (sage-math/libm) sine path:
    // indices 0..16 are the base table, above that the filter follows
    // 1 - sin(90deg * (index - 16) / 240).
    assert_eq!(adaptive_filter(0), 0.000_000_01);
    assert_eq!(adaptive_filter(8), 1.0);
    assert_eq!(adaptive_filter(15), 10_000_000.0);
    assert_eq!(adaptive_filter(16), 1.0); // 1 - sin(0)
    // Index 136: ratio 0.5 -> 1 - sin(45deg) = 1 - sqrt(2)/2.
    let mid = adaptive_filter(136);
    assert!((mid - 0.292_893_22_f32).abs() < 1e-6, "mid={mid}");
    // Index 255: ratio 239/240 -> 1 - sin(89.625deg), near zero.
    let end = adaptive_filter(255);
    assert!((1e-5..3e-5).contains(&end), "end={end}");
}
