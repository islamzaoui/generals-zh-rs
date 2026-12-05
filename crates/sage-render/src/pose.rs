//! CPU hierarchy pose evaluation for classic and compressed W3D animations.
//!
//! Channel identifiers follow the pinned WW3D2 `w3d_file.h` definitions:
//! classic X/Y/Z/XR/YR/ZR/Q are 0..=6, time-coded channels are 7..=10,
//! and adaptive-delta channels are 11..=14.

use glam::{EulerRot, Mat4, Quat, Vec3};
use sage_w3d::{
    W3dAnimation, W3dBitChannel, W3dCompressedAnimation, W3dCompressedBitChannel,
    W3dCompressedChannel, W3dHierarchy, W3dPivot,
};

/// An animation stream which can be evaluated against a W3D hierarchy.
#[derive(Debug, Clone, Copy)]
pub enum W3dAnimationRef<'a> {
    /// Uncompressed, frame-indexed animation.
    Classic(&'a W3dAnimation),
    /// Time-coded or adaptive-delta compressed animation.
    Compressed(&'a W3dCompressedAnimation),
}

/// Errors raised while constructing a hierarchy pose.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PoseError {
    /// The requested sample time is not finite.
    #[error("animation time must be finite")]
    InvalidTime,
    /// Animation metadata refers to a pivot outside the supplied hierarchy.
    #[error("animation channel references pivot {0}, outside the hierarchy")]
    InvalidPivot(usize),
    /// A hierarchy pivot is invalid or cyclic.
    #[error("hierarchy contains invalid parent relationships")]
    InvalidHierarchy,
    /// A pivot fixup array does not match the hierarchy pivot count.
    #[error("pivot-fixup count does not match the hierarchy")]
    InvalidFixups,
    /// An animation contains a non-finite or zero-length quaternion.
    #[error("animation contains an invalid rotation quaternion")]
    InvalidQuaternion,
    /// A bind transform or pivot-fixup matrix contains invalid values.
    #[error("hierarchy contains a non-finite bind transform")]
    InvalidBindTransform,
}

/// One evaluated hierarchy pose.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dPose {
    /// Pivot-to-world matrices, in hierarchy pivot order.
    pub world_matrices: Vec<Mat4>,
    /// Skinning matrices which transform vertices from bind pose into this pose.
    pub skinning_matrices: Vec<Mat4>,
    /// Visibility state for each pivot after applying animation visibility channels.
    pub visible: Vec<bool>,
    /// Sampled animation frame, expressed as a floating-point frame index.
    pub frame: f32,
}

/// Evaluates a hierarchy in bind pose or at a time within an animation.
///
/// W3D channel values are motion deltas. Translation channels are added to
/// the pivot's bind translation, while animated quaternion/Euler rotations
/// are composed with the bind rotation. Missing channels contribute identity
/// motion. Time is clamped to the animation's final frame.
///
/// The optional pivot-fixup matrices are interpreted as bind-space correction
/// transforms; when absent, inverse bind-pose matrices are calculated.
///
/// # Errors
/// Returns an error for invalid time, malformed hierarchy links, pivot indices,
/// or fixup cardinality.
pub fn evaluate_pose(
    hierarchy: &W3dHierarchy,
    animation: Option<W3dAnimationRef<'_>>,
    time_seconds: f32,
) -> Result<W3dPose, PoseError> {
    if !time_seconds.is_finite() {
        return Err(PoseError::InvalidTime);
    }
    let count = hierarchy.pivots.len();
    if hierarchy.pivot_count as usize != count {
        return Err(PoseError::InvalidHierarchy);
    }
    if !hierarchy.pivot_fixups.is_empty() && hierarchy.pivot_fixups.len() != count {
        return Err(PoseError::InvalidFixups);
    }
    if hierarchy.pivots.iter().any(|pivot| {
        !pivot.translation.iter().all(|value| value.is_finite())
            || !pivot.euler_angles.iter().all(|value| value.is_finite())
            || !pivot.rotation.iter().all(|value| value.is_finite())
            || !Quat::from_xyzw(
                pivot.rotation[0],
                pivot.rotation[1],
                pivot.rotation[2],
                pivot.rotation[3],
            )
            .length_squared()
            .is_finite()
            || Quat::from_xyzw(
                pivot.rotation[0],
                pivot.rotation[1],
                pivot.rotation[2],
                pivot.rotation[3],
            )
            .length_squared()
                <= 1.0e-12
    }) || hierarchy
        .pivot_fixups
        .iter()
        .any(|rows| !rows.iter().flatten().all(|value| value.is_finite()))
    {
        return Err(PoseError::InvalidBindTransform);
    }
    match animation {
        Some(W3dAnimationRef::Classic(anim)) => {
            if anim
                .decoded_channels
                .iter()
                .any(|channel| channel.pivot as usize >= count)
                || anim
                    .decoded_bit_channels
                    .iter()
                    .any(|channel| channel.pivot as usize >= count)
            {
                return Err(PoseError::InvalidPivot(count));
            }
        }
        Some(W3dAnimationRef::Compressed(anim)) => {
            if anim
                .decoded_channels
                .iter()
                .any(|channel| channel.pivot as usize >= count)
                || anim
                    .decoded_bit_channels
                    .iter()
                    .any(|channel| channel.pivot as usize >= count)
            {
                return Err(PoseError::InvalidPivot(count));
            }
        }
        None => {}
    }
    let mut bind_world = vec![Mat4::IDENTITY; count];
    let mut world = vec![Mat4::IDENTITY; count];
    let mut visible = vec![true; count];
    let (frame, frame_count) = match animation {
        None => (0.0, 1_u32),
        Some(W3dAnimationRef::Classic(anim)) => (
            (time_seconds.max(0.0) * anim.frame_rate as f32)
                .min(anim.frame_count.saturating_sub(1) as f32),
            anim.frame_count.max(1),
        ),
        Some(W3dAnimationRef::Compressed(anim)) => (
            (time_seconds.max(0.0) * f32::from(anim.frame_rate))
                .min(anim.frame_count.saturating_sub(1) as f32),
            anim.frame_count.max(1),
        ),
    };

    let mut locals = Vec::with_capacity(count);
    for (index, pivot) in hierarchy.pivots.iter().enumerate() {
        let (translation_delta, rotation_delta, is_visible) = match animation {
            None => (Vec3::ZERO, Quat::IDENTITY, true),
            Some(W3dAnimationRef::Classic(anim)) => {
                let mut translation = Vec3::ZERO;
                let mut euler = Vec3::ZERO;
                let mut quaternion = None;
                for channel in anim
                    .decoded_channels
                    .iter()
                    .filter(|c| c.pivot as usize == index)
                {
                    match channel.flags {
                        0..=2 => {
                            let values = sample_classic(
                                &channel.values,
                                channel.first_frame,
                                channel.last_frame,
                                frame,
                            );
                            translation[channel.flags as usize] =
                                values.first().copied().unwrap_or(0.0);
                        }
                        3..=5 => {
                            let values = sample_classic(
                                &channel.values,
                                channel.first_frame,
                                channel.last_frame,
                                frame,
                            );
                            euler[(channel.flags - 3) as usize] =
                                values.first().copied().unwrap_or(0.0);
                        }
                        6 => {
                            quaternion = Some(sample_classic_quaternion(
                                &channel.values,
                                channel.first_frame,
                                channel.last_frame,
                                frame,
                            )?);
                        }
                        _ => {}
                    }
                }
                let rotation = quaternion
                    .unwrap_or_else(|| Quat::from_euler(EulerRot::XYZ, euler.x, euler.y, euler.z));
                let visibility = anim
                    .decoded_bit_channels
                    .iter()
                    .filter(|c| c.pivot as usize == index)
                    .fold(true, |_, channel| sample_classic_visibility(channel, frame));
                (translation, rotation, visibility)
            }
            Some(W3dAnimationRef::Compressed(anim)) => {
                let mut translation = Vec3::ZERO;
                let mut quaternion = None;
                for channel in anim
                    .decoded_channels
                    .iter()
                    .filter(|c| c.pivot as usize == index)
                {
                    match channel.flags {
                        7..=9 => {
                            let values = sample_compressed(channel, frame, frame_count);
                            translation[(channel.flags - 7) as usize] =
                                values.first().copied().unwrap_or(0.0);
                        }
                        11..=13 => {
                            let values = sample_compressed(channel, frame, frame_count);
                            translation[(channel.flags - 11) as usize] =
                                values.first().copied().unwrap_or(0.0);
                        }
                        10 | 14 => {
                            quaternion =
                                Some(sample_compressed_quaternion(channel, frame, frame_count)?);
                        }
                        _ => {}
                    }
                }
                let visibility = anim
                    .decoded_bit_channels
                    .iter()
                    .filter(|c| c.pivot as usize == index)
                    .fold(true, |_, channel| {
                        sample_compressed_visibility(channel, frame)
                    });
                (
                    translation,
                    quaternion.unwrap_or(Quat::IDENTITY),
                    visibility,
                )
            }
        };
        if !translation_delta.is_finite()
            || !rotation_delta
                .to_array()
                .iter()
                .all(|value| value.is_finite())
            || !rotation_delta.length_squared().is_finite()
            || rotation_delta.length_squared() <= 1.0e-12
        {
            return Err(PoseError::InvalidQuaternion);
        }
        let bind_rotation = Quat::from_xyzw(
            pivot.rotation[0],
            pivot.rotation[1],
            pivot.rotation[2],
            pivot.rotation[3],
        )
        .normalize();
        let animated_rotation = (bind_rotation * rotation_delta).normalize();
        let translation = Vec3::from_array(pivot.translation) + translation_delta;
        if !animated_rotation
            .to_array()
            .iter()
            .all(|value| value.is_finite())
            || !translation.is_finite()
        {
            return Err(PoseError::InvalidBindTransform);
        }
        let local = Mat4::from_rotation_translation(animated_rotation, translation);
        locals.push(local);
        visible[index] = is_visible;
    }

    // Parent indices need not be stored before their children. Resolve each
    // chain iteratively so even very deep hierarchies cannot overflow the stack.
    resolve_worlds(hierarchy, &locals, &mut world, &mut visible)?;
    // Bind-world transforms are evaluated independently of the animation.
    let bind_locals = hierarchy
        .pivots
        .iter()
        .map(pivot_matrix)
        .collect::<Result<Vec<_>, _>>()?;
    let mut bind_visibility = vec![true; count];
    resolve_worlds(
        hierarchy,
        &bind_locals,
        &mut bind_world,
        &mut bind_visibility,
    )?;

    let mut skinning = Vec::with_capacity(count);
    for index in 0..count {
        let inverse_bind = if hierarchy.pivot_fixups.is_empty() {
            bind_world[index].inverse()
        } else {
            fixup_matrix(&hierarchy.pivot_fixups[index])
        };
        skinning.push(world[index] * inverse_bind);
    }

    Ok(W3dPose {
        world_matrices: world,
        skinning_matrices: skinning,
        visible,
        frame,
    })
}

fn pivot_matrix(pivot: &W3dPivot) -> Result<Mat4, PoseError> {
    let rotation = Quat::from_xyzw(
        pivot.rotation[0],
        pivot.rotation[1],
        pivot.rotation[2],
        pivot.rotation[3],
    )
    .normalize();
    if !pivot.translation.iter().all(|value| value.is_finite()) {
        return Err(PoseError::InvalidBindTransform);
    }
    Ok(Mat4::from_rotation_translation(
        rotation,
        Vec3::from_array(pivot.translation),
    ))
}

fn fixup_matrix(rows: &[[f32; 3]; 4]) -> Mat4 {
    Mat4::from_cols(
        glam::Vec4::new(rows[0][0], rows[1][0], rows[2][0], 0.0),
        glam::Vec4::new(rows[0][1], rows[1][1], rows[2][1], 0.0),
        glam::Vec4::new(rows[0][2], rows[1][2], rows[2][2], 0.0),
        glam::Vec4::new(rows[3][0], rows[3][1], rows[3][2], 1.0),
    )
}

fn resolve_worlds(
    hierarchy: &W3dHierarchy,
    locals: &[Mat4],
    world: &mut [Mat4],
    visible: &mut [bool],
) -> Result<(), PoseError> {
    if locals.len() != hierarchy.pivots.len()
        || world.len() != locals.len()
        || visible.len() != locals.len()
    {
        return Err(PoseError::InvalidHierarchy);
    }

    let mut state = vec![0_u8; locals.len()];
    for start in 0..locals.len() {
        if state[start] == 2 {
            continue;
        }
        let mut path = Vec::new();
        let mut current = start;
        loop {
            match state[current] {
                2 => break,
                1 => return Err(PoseError::InvalidHierarchy),
                _ => {}
            }
            state[current] = 1;
            path.push(current);
            let parent = hierarchy.pivots[current].parent_index;
            if parent == u32::MAX {
                break;
            }
            let parent = parent as usize;
            if parent >= locals.len() || parent == current {
                return Err(PoseError::InvalidHierarchy);
            }
            current = parent;
        }

        while let Some(index) = path.pop() {
            let parent = hierarchy.pivots[index].parent_index;
            if parent == u32::MAX {
                world[index] = locals[index];
            } else {
                let parent = parent as usize;
                world[index] = world[parent] * locals[index];
                let parent_visible = visible[parent];
                visible[index] = visible[index] && parent_visible;
            }
            state[index] = 2;
        }
    }
    Ok(())
}

fn sample_classic_quaternion(
    values: &[Vec<f32>],
    first: u16,
    last: u16,
    frame: f32,
) -> Result<Quat, PoseError> {
    if values.is_empty() {
        return Ok(Quat::IDENTITY);
    }
    let sample = frame.clamp(f32::from(first), f32::from(last)) - f32::from(first);
    let low = (sample.floor() as usize).min(values.len() - 1);
    let high = (low + 1).min(values.len() - 1);
    sample_quaternion_values(values, low, high, sample.fract())
}

fn sample_compressed_quaternion(
    channel: &W3dCompressedChannel,
    frame: f32,
    frame_count: u32,
) -> Result<Quat, PoseError> {
    if channel.values.is_empty() {
        return Ok(Quat::IDENTITY);
    }
    if !channel.time_codes.is_empty() {
        let upper = channel
            .time_codes
            .partition_point(|value| *value as f32 <= frame);
        let low = upper.saturating_sub(1).min(channel.values.len() - 1);
        let high = (low + 1).min(channel.values.len() - 1);
        if low == high || channel.binary_movement.get(low).copied().unwrap_or(false) {
            return sample_quaternion_values(&channel.values, low, low, 0.0);
        }
        let t0 = channel.time_codes[low] as f32;
        let t1 = channel.time_codes[high] as f32;
        let alpha = if t1 > t0 {
            ((frame - t0) / (t1 - t0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        return sample_quaternion_values(&channel.values, low, high, alpha);
    }
    let position = (frame.clamp(0.0, frame_count.saturating_sub(1) as f32)
        / frame_count.saturating_sub(1).max(1) as f32)
        * channel.values.len().saturating_sub(1) as f32;
    let low = position.floor() as usize;
    let high = (low + 1).min(channel.values.len() - 1);
    sample_quaternion_values(&channel.values, low, high, position.fract())
}

fn sample_quaternion_values(
    values: &[Vec<f32>],
    low: usize,
    high: usize,
    alpha: f32,
) -> Result<Quat, PoseError> {
    let read = |index: usize| -> Result<Quat, PoseError> {
        let value = values.get(index).ok_or(PoseError::InvalidQuaternion)?;
        if value.len() < 4 || !value[..4].iter().all(|component| component.is_finite()) {
            return Err(PoseError::InvalidQuaternion);
        }
        let quaternion = Quat::from_xyzw(value[0], value[1], value[2], value[3]);
        if quaternion.length_squared() <= 1.0e-12 {
            return Err(PoseError::InvalidQuaternion);
        }
        Ok(quaternion.normalize())
    };
    let first = read(low)?;
    let second = read(high)?;
    Ok(first.slerp(second, alpha.clamp(0.0, 1.0)).normalize())
}

fn sample_classic(values: &[Vec<f32>], first: u16, last: u16, frame: f32) -> Vec<f32> {
    if values.is_empty() {
        return Vec::new();
    }
    let clamped = frame.clamp(f32::from(first), f32::from(last));
    let sample = clamped - f32::from(first);
    let low = (sample.floor() as usize).min(values.len() - 1);
    let high = (low + 1).min(values.len() - 1);
    let alpha = sample.fract();
    values[low]
        .iter()
        .zip(&values[high])
        .map(|(a, b)| a + (b - a) * alpha)
        .collect()
}

fn sample_compressed(channel: &W3dCompressedChannel, frame: f32, frame_count: u32) -> Vec<f32> {
    if channel.values.is_empty() {
        return Vec::new();
    }
    if !channel.time_codes.is_empty() {
        let time = frame.max(0.0);
        let upper = channel
            .time_codes
            .partition_point(|value| *value as f32 <= time);
        let low = upper.saturating_sub(1).min(channel.values.len() - 1);
        let high = (low + 1).min(channel.values.len() - 1);
        if low == high || channel.binary_movement.get(low).copied().unwrap_or(false) {
            return channel.values[low].clone();
        }
        let t0 = channel.time_codes[low] as f32;
        let t1 = channel.time_codes[high] as f32;
        let alpha = if t1 > t0 {
            ((time - t0) / (t1 - t0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        return channel.values[low]
            .iter()
            .zip(&channel.values[high])
            .map(|(a, b)| a + (b - a) * alpha)
            .collect();
    }
    let position = (frame.clamp(0.0, frame_count.saturating_sub(1) as f32)
        / frame_count.saturating_sub(1).max(1) as f32)
        * channel.values.len().saturating_sub(1) as f32;
    let low = position.floor() as usize;
    let high = (low + 1).min(channel.values.len() - 1);
    let alpha = position.fract();
    channel.values[low]
        .iter()
        .zip(&channel.values[high])
        .map(|(a, b)| a + (b - a) * alpha)
        .collect()
}

fn sample_classic_visibility(channel: &W3dBitChannel, frame: f32) -> bool {
    if frame < f32::from(channel.first_frame) || frame > f32::from(channel.last_frame) {
        return channel.default_value;
    }
    channel
        .values
        .get((frame.floor() as u16 - channel.first_frame) as usize)
        .copied()
        .unwrap_or(channel.default_value)
}

fn sample_compressed_visibility(channel: &W3dCompressedBitChannel, frame: f32) -> bool {
    if channel.time_codes.is_empty() {
        return channel.default_value;
    }
    let upper = channel
        .time_codes
        .partition_point(|value| *value as f32 <= frame);
    if upper == 0 {
        channel.default_value
    } else {
        channel
            .values
            .get(upper - 1)
            .copied()
            .unwrap_or(channel.default_value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sage_w3d::{W3dAnimationChannel, W3dHierarchy, W3dPivot};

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
            pivot_count: pivots.len() as u32,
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
}
