//! Deterministic math primitives for the SAGE engine (`WWMath` and `GameMath`).
//!
//! Transcendental operations use libm rather than platform-dependent standard
//! library implementations. Basic vector and matrix types are supplied by glam.

#![warn(missing_docs)]

mod geometry;

pub use geometry::{AABox, Aabb, OBBox, Obb, Plane, Sphere};
pub use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

/// WWMath-compatible three-dimensional matrix spelling.
pub type Matrix3 = Mat3;
/// WWMath-compatible four-dimensional matrix spelling.
pub type Matrix3D = Mat4;
/// WWMath-compatible quaternion spelling.
pub type Quaternion = Quat;
/// WWMath-compatible two-dimensional vector spelling.
pub type Vector2 = Vec2;
/// WWMath-compatible three-dimensional vector spelling.
pub type Vector3 = Vec3;
/// WWMath-compatible four-dimensional vector spelling.
pub type Vector4 = Vec4;

/// Deterministic sine via libm's fdlibm-backed implementation.
#[inline]
#[must_use]
pub fn sin_f32(radians: f32) -> f32 {
    libm::sinf(radians)
}

/// Deterministic cosine via libm's fdlibm-backed implementation.
#[inline]
#[must_use]
pub fn cos_f32(radians: f32) -> f32 {
    libm::cosf(radians)
}

/// Deterministic square root via libm.
#[inline]
#[must_use]
pub fn sqrt_f32(value: f32) -> f32 {
    libm::sqrtf(value)
}

/// Deterministic atan2 via libm.
#[inline]
#[must_use]
pub fn atan2_f32(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}

/// Deterministic power via libm.
#[inline]
#[must_use]
pub fn pow_f32(base: f32, exponent: f32) -> f32 {
    libm::powf(base, exponent)
}

/// Deterministic inverse square root built from libm square root.
#[inline]
#[must_use]
pub fn inverse_sqrt_f32(value: f32) -> f32 {
    1.0 / sqrt_f32(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trig_identities_are_deterministic() {
        let angle = 0.75_f32;
        let s = sin_f32(angle);
        let c = cos_f32(angle);
        assert!((s * s + c * c - 1.0).abs() < 1e-6);
    }

    #[test]
    fn deterministic_wrappers_cover_common_game_math() {
        assert_eq!(sqrt_f32(9.0), 3.0);
        assert_eq!(pow_f32(2.0, 3.0), 8.0);
        assert_eq!(atan2_f32(0.0, 1.0), 0.0);
        assert_eq!(inverse_sqrt_f32(4.0), 0.5);
    }
}
