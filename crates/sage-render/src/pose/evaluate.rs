//! Hierarchy pose evaluation for classic and compressed W3D animations.

#![allow(clippy::cast_precision_loss)]

use glam::{EulerRot, Mat4, Quat, Vec3};
use sage_w3d::{W3dAnimation, W3dCompressedAnimation, W3dHierarchy, W3dPivot};

use super::hierarchy::{fixup_matrix, pivot_matrix, resolve_worlds};
use super::sampling::{
    sample_classic, sample_classic_quaternion, sample_classic_visibility, sample_compressed,
    sample_compressed_quaternion, sample_compressed_visibility,
};
use super::types::{PoseError, W3dAnimationRef, W3dPose};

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
    let count = validate_hierarchy(hierarchy)?;
    validate_animation_pivots(animation, count)?;
    let (frame, frame_count) = sample_frame(animation, time_seconds);

    let mut locals = Vec::with_capacity(count);
    let mut world = vec![Mat4::IDENTITY; count];
    let mut visible = vec![true; count];
    for (index, pivot) in hierarchy.pivots.iter().enumerate() {
        let (translation_delta, rotation_delta, is_visible) = match animation {
            None => (Vec3::ZERO, Quat::IDENTITY, true),
            Some(W3dAnimationRef::Classic(anim)) => classic_pivot_motion(anim, index, frame)?,
            Some(W3dAnimationRef::Compressed(anim)) => {
                compressed_pivot_motion(anim, index, frame, frame_count)?
            }
        };
        locals.push(local_matrix(pivot, translation_delta, rotation_delta)?);
        visible[index] = is_visible;
    }

    // Parent indices need not be stored before their children. Resolve each
    // chain iteratively so even very deep hierarchies cannot overflow the stack.
    resolve_worlds(hierarchy, &locals, &mut world, &mut visible)?;
    // Bind-world transforms are evaluated independently of the animation.
    let bind_world = bind_world_matrices(hierarchy, count)?;
    let skinning = skinning_matrices(hierarchy, &world, &bind_world);

    Ok(W3dPose {
        world_matrices: world,
        skinning_matrices: skinning,
        visible,
        frame,
    })
}

fn validate_hierarchy(hierarchy: &W3dHierarchy) -> Result<usize, PoseError> {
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
    Ok(count)
}

fn validate_animation_pivots(
    animation: Option<W3dAnimationRef<'_>>,
    count: usize,
) -> Result<(), PoseError> {
    let invalid_pivot = match animation {
        Some(W3dAnimationRef::Classic(anim)) => {
            anim.decoded_channels
                .iter()
                .any(|channel| channel.pivot as usize >= count)
                || anim
                    .decoded_bit_channels
                    .iter()
                    .any(|channel| channel.pivot as usize >= count)
        }
        Some(W3dAnimationRef::Compressed(anim)) => {
            anim.decoded_channels
                .iter()
                .any(|channel| channel.pivot as usize >= count)
                || anim
                    .decoded_bit_channels
                    .iter()
                    .any(|channel| channel.pivot as usize >= count)
        }
        None => false,
    };
    if invalid_pivot {
        return Err(PoseError::InvalidPivot(count));
    }
    Ok(())
}

fn sample_frame(animation: Option<W3dAnimationRef<'_>>, time_seconds: f32) -> (f32, u32) {
    match animation {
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
    }
}

fn classic_pivot_motion(
    anim: &W3dAnimation,
    index: usize,
    frame: f32,
) -> Result<(Vec3, Quat, bool), PoseError> {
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
                translation[channel.flags as usize] = values.first().copied().unwrap_or(0.0);
            }
            3..=5 => {
                let values = sample_classic(
                    &channel.values,
                    channel.first_frame,
                    channel.last_frame,
                    frame,
                );
                euler[(channel.flags - 3) as usize] = values.first().copied().unwrap_or(0.0);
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
    let rotation =
        quaternion.unwrap_or_else(|| Quat::from_euler(EulerRot::XYZ, euler.x, euler.y, euler.z));
    // Multiple visibility channels on one pivot AND together: any channel
    // hiding the pivot wins, regardless of channel order.
    let visibility = anim
        .decoded_bit_channels
        .iter()
        .filter(|c| c.pivot as usize == index)
        .fold(true, |visible, channel| {
            visible && sample_classic_visibility(channel, frame)
        });
    Ok((translation, rotation, visibility))
}

fn compressed_pivot_motion(
    anim: &W3dCompressedAnimation,
    index: usize,
    frame: f32,
    frame_count: u32,
) -> Result<(Vec3, Quat, bool), PoseError> {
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
                translation[(channel.flags - 7) as usize] = values.first().copied().unwrap_or(0.0);
            }
            11..=13 => {
                let values = sample_compressed(channel, frame, frame_count);
                translation[(channel.flags - 11) as usize] = values.first().copied().unwrap_or(0.0);
            }
            10 | 14 => {
                quaternion = Some(sample_compressed_quaternion(channel, frame, frame_count)?);
            }
            _ => {}
        }
    }
    let visibility = anim
        .decoded_bit_channels
        .iter()
        .filter(|c| c.pivot as usize == index)
        .fold(true, |visible, channel| {
            visible && sample_compressed_visibility(channel, frame)
        });
    Ok((
        translation,
        quaternion.unwrap_or(Quat::IDENTITY),
        visibility,
    ))
}

fn local_matrix(
    pivot: &W3dPivot,
    translation_delta: Vec3,
    rotation_delta: Quat,
) -> Result<Mat4, PoseError> {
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
    Ok(Mat4::from_rotation_translation(
        animated_rotation,
        translation,
    ))
}

fn bind_world_matrices(hierarchy: &W3dHierarchy, count: usize) -> Result<Vec<Mat4>, PoseError> {
    let bind_locals = hierarchy
        .pivots
        .iter()
        .map(pivot_matrix)
        .collect::<Result<Vec<_>, _>>()?;
    let mut bind_world = vec![Mat4::IDENTITY; count];
    let mut bind_visibility = vec![true; count];
    resolve_worlds(
        hierarchy,
        &bind_locals,
        &mut bind_world,
        &mut bind_visibility,
    )?;
    Ok(bind_world)
}

fn skinning_matrices(hierarchy: &W3dHierarchy, world: &[Mat4], bind_world: &[Mat4]) -> Vec<Mat4> {
    let mut skinning = Vec::with_capacity(world.len());
    for (index, world_matrix) in world.iter().enumerate() {
        let inverse_bind = if hierarchy.pivot_fixups.is_empty() {
            bind_world[index].inverse()
        } else {
            fixup_matrix(&hierarchy.pivot_fixups[index])
        };
        skinning.push(*world_matrix * inverse_bind);
    }
    skinning
}
