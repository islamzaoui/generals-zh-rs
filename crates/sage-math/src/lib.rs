//! Deterministic math primitives for the SAGE engine.
//!
//! Ported from `WWMath` and the pinned Generals/Zero Hour source tree.
//! glam supplies compact vector storage; the affine matrix and quaternion
//! APIs below preserve the corresponding Westwood type shapes.

#![warn(missing_docs)]

pub mod geometry;
#[path = "matrix-quaternion.rs"]
pub mod matrix_quaternion;
#[path = "vector-ext.rs"]
pub mod vector_ext;
pub mod wwmath;

pub use geometry::{
    AABox, Aabb, CenterExtentAabb, MinMaxAabb, OBBox, Obb, Plane, PlaneSide, Sphere,
};
pub use matrix_quaternion::{Matrix3D, Matrix3x3, Quaternion};
pub use vector_ext::{Vector2Ext, Vector3Ext, Vector4Ext};
pub use wwmath::*;

/// glam quaternion, retained for callers using native glam APIs.
pub use glam::Quat as GlamQuat;
pub use glam::{Mat3, Mat4, Vec2, Vec3, Vec4};

/// Westwood three-by-three matrix spelling.
pub type Matrix3 = Matrix3x3;
/// Westwood four-by-four matrix spelling.
pub type Matrix4 = Mat4;
/// Original `WWMath` Matrix4x4-compatible storage alias.
pub type Matrix4x4 = Mat4;
/// Original `WWMath` Quaternion spelling.
pub type Quat = Quaternion;
/// Original `WWMath` Vector2 spelling.
pub type Vector2 = Vec2;
/// Original `WWMath` Vector3 spelling.
pub type Vector3 = Vec3;
/// Original `WWMath` Vector4 spelling.
pub type Vector4 = Vec4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_scalar_wrappers_are_deterministic() {
        let angle = 0.75_f32;
        let s = sin_f32(angle);
        let c = cos_f32(angle);
        assert!((s * s + c * c - 1.0).abs() < 1.0e-6);
        assert_eq!(sqrt_f32(9.0), 3.0);
        assert_eq!(pow_f32(2.0, 3.0), 8.0);
        assert_eq!(atan2_f32(0.0, 1.0), 0.0);
        assert_eq!(inverse_sqrt_f32(4.0), 0.5);
    }
}
