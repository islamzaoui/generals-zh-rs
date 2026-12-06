use glam::{Mat4, Vec3};
use sage_w3d::{W3dAnimation, W3dAnimationChannel, W3dBitChannel, W3dHierarchy, W3dPivot};

use super::sampling::sample_quaternion_values;
use super::*;

fn pivot(name: &str, parent_index: u32, translation: [f32; 3]) -> W3dPivot {
    W3dPivot {
        name: name.into(),
        parent_index,
        translation,
        euler_angles: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
    }
}

fn hierarchy(pivots: Vec<W3dPivot>) -> W3dHierarchy {
    W3dHierarchy {
        version: 1,
        name: "test".into(),
        pivot_count: u32::try_from(pivots.len()).unwrap_or(u32::MAX),
        center: [0.0; 3],
        pivots,
        pivot_fixups: Vec::new(),
        chunks: Vec::new(),
    }
}

#[test]
fn hierarchy_world_transforms_include_parent_chain_and_bind_inverse() {
    let h = hierarchy(vec![
        pivot("root", u32::MAX, [2.0, 0.0, 0.0]),
        pivot("child", 0, [0.0, 3.0, 0.0]),
    ]);
    let pose = evaluate_pose(&h, None, 0.0).unwrap();
    assert_eq!(
        pose.world_matrices[1].transform_point3(Vec3::ZERO),
        Vec3::new(2.0, 3.0, 0.0)
    );
    assert!(
        pose.skinning_matrices
            .iter()
            .all(|m| m.abs_diff_eq(Mat4::IDENTITY, 1.0e-5))
    );
}

#[test]
fn classic_translation_channels_are_interpolated_and_skin_matrices_update() {
    let h = hierarchy(vec![pivot("root", u32::MAX, [1.0, 0.0, 0.0])]);
    let anim = W3dAnimation {
        version: 1,
        name: "move".into(),
        hierarchy_name: "test".into(),
        frame_count: 3,
        frame_rate: 1,
        channels: Vec::new(),
        decoded_channels: vec![W3dAnimationChannel {
            first_frame: 0,
            last_frame: 2,
            vector_len: 1,
            flags: 0,
            pivot: 0,
            values: vec![vec![0.0], vec![2.0], vec![4.0]],
        }],
        decoded_bit_channels: Vec::new(),
        chunks: Vec::new(),
    };
    let pose = evaluate_pose(&h, Some(W3dAnimationRef::Classic(&anim)), 1.5).unwrap();
    assert_eq!(
        pose.world_matrices[0].transform_point3(Vec3::ZERO),
        Vec3::new(4.0, 0.0, 0.0)
    );
    assert_eq!(
        pose.skinning_matrices[0].transform_point3(Vec3::ZERO),
        Vec3::new(3.0, 0.0, 0.0)
    );
}

#[test]
fn quaternion_samples_use_spherical_interpolation() {
    let values = vec![vec![0.0, 0.0, 0.0, 1.0], vec![0.0, 0.0, 1.0, 0.0]];
    let half = sample_quaternion_values(&values, 0, 1, 0.5).unwrap();
    let rotated = half * Vec3::X;
    assert!(rotated.x.abs() < 1.0e-4);
    assert!((rotated.y.abs() - 1.0).abs() < 1.0e-4);
}

#[test]
fn invalid_zero_length_quaternions_are_rejected() {
    let values = vec![vec![0.0, 0.0, 0.0, 0.0]];
    assert_eq!(
        sample_quaternion_values(&values, 0, 0, 0.0),
        Err(PoseError::InvalidQuaternion),
    );
}

#[test]
fn hidden_parent_pivots_hide_all_descendants() {
    let h = hierarchy(vec![
        pivot("root", u32::MAX, [0.0; 3]),
        pivot("child", 0, [0.0; 3]),
        pivot("grandchild", 1, [0.0; 3]),
    ]);
    let animation = W3dAnimation {
        version: 1,
        name: "visibility".into(),
        hierarchy_name: "test".into(),
        frame_count: 1,
        frame_rate: 1,
        channels: Vec::new(),
        decoded_channels: Vec::new(),
        decoded_bit_channels: vec![W3dBitChannel {
            first_frame: 0,
            last_frame: 0,
            flags: 0,
            pivot: 0,
            default_value: true,
            values: vec![false],
        }],
        chunks: Vec::new(),
    };
    let pose = evaluate_pose(&h, Some(W3dAnimationRef::Classic(&animation)), 0.0).unwrap();
    assert_eq!(pose.visible, vec![false, false, false]);
}

#[test]
fn multiple_visibility_channels_and_together_regardless_of_order() {
    let h = hierarchy(vec![pivot("root", u32::MAX, [0.0; 3])]);
    let bit = |value: bool| W3dBitChannel {
        first_frame: 0,
        last_frame: 0,
        flags: 0,
        pivot: 0,
        default_value: true,
        values: vec![value],
    };
    for channels in [
        vec![bit(true), bit(false)],
        vec![bit(false), bit(true)],
        vec![bit(false), bit(false)],
    ] {
        let animation = W3dAnimation {
            version: 1,
            name: "visibility".into(),
            hierarchy_name: "test".into(),
            frame_count: 1,
            frame_rate: 1,
            channels: Vec::new(),
            decoded_channels: Vec::new(),
            decoded_bit_channels: channels,
            chunks: Vec::new(),
        };
        let pose = evaluate_pose(&h, Some(W3dAnimationRef::Classic(&animation)), 0.0).unwrap();
        assert_eq!(pose.visible, vec![false]);
    }
    let animation = W3dAnimation {
        version: 1,
        name: "visibility".into(),
        hierarchy_name: "test".into(),
        frame_count: 1,
        frame_rate: 1,
        channels: Vec::new(),
        decoded_channels: Vec::new(),
        decoded_bit_channels: vec![bit(true), bit(true)],
        chunks: Vec::new(),
    };
    let pose = evaluate_pose(&h, Some(W3dAnimationRef::Classic(&animation)), 0.0).unwrap();
    assert_eq!(pose.visible, vec![true]);
}

#[test]
fn deep_parent_chains_are_resolved_without_recursion() {
    let pivots = (0..16_384)
        .map(|index| {
            pivot(
                "joint",
                if index == 0 { u32::MAX } else { index - 1 },
                [1.0, 0.0, 0.0],
            )
        })
        .collect();
    let pose = evaluate_pose(&hierarchy(pivots), None, 0.0).unwrap();
    let x = pose.world_matrices[16_383].transform_point3(Vec3::ZERO).x;
    assert!((x - 16_384.0).abs() < 1.0);
}

#[test]
fn invalid_bind_quaternions_are_rejected() {
    let mut root = pivot("root", u32::MAX, [0.0; 3]);
    root.rotation = [0.0; 4];
    assert_eq!(
        evaluate_pose(&hierarchy(vec![root]), None, 0.0),
        Err(PoseError::InvalidBindTransform)
    );
}

#[test]
fn malformed_parent_cycles_are_rejected() {
    let h = hierarchy(vec![pivot("a", 1, [0.0; 3]), pivot("b", 0, [0.0; 3])]);
    assert_eq!(
        evaluate_pose(&h, None, 0.0),
        Err(PoseError::InvalidHierarchy)
    );
}
