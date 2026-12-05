//! Bind transforms and parent-chain world-transform resolution.

use glam::{Mat4, Quat, Vec3};
use sage_w3d::{W3dHierarchy, W3dPivot};

use super::types::PoseError;

pub(super) fn pivot_matrix(pivot: &W3dPivot) -> Result<Mat4, PoseError> {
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

pub(super) fn fixup_matrix(rows: &[[f32; 3]; 4]) -> Mat4 {
    Mat4::from_cols(
        glam::Vec4::new(rows[0][0], rows[1][0], rows[2][0], 0.0),
        glam::Vec4::new(rows[0][1], rows[1][1], rows[2][1], 0.0),
        glam::Vec4::new(rows[0][2], rows[1][2], rows[2][2], 0.0),
        glam::Vec4::new(rows[3][0], rows[3][1], rows[3][2], 1.0),
    )
}

pub(super) fn resolve_worlds(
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
