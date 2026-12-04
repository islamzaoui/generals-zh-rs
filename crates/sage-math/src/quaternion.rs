//! Quaternion implementation for SAGE's Westwood-compatible math layer.

use crate::{cos_f32, sin_f32, sqrt_f32};
use glam::Vec3;
use std::ops::{Add, Mul, Sub};

use super::Matrix3x3;

/// Unit-rotation quaternion matching the original `Quaternion` class.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quaternion {
    /// X component.
    pub x: f32,
    /// Y component.
    pub y: f32,
    /// Z component.
    pub z: f32,
    /// Scalar W component.
    pub w: f32,
}
impl Default for Quaternion {
    fn default() -> Self {
        Self::identity()
    }
}

impl Quaternion {
    /// Creates a quaternion from XYZW components.
    #[must_use]
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }

    /// Identity rotation.
    #[must_use]
    pub const fn identity() -> Self {
        Self::new(0.0, 0.0, 0.0, 1.0)
    }

    /// Builds a quaternion from a non-zero axis and angle.
    #[must_use]
    pub fn from_axis_angle(axis: Vec3, radians: f32) -> Option<Self> {
        let len2 = axis.length_squared();
        if !len2.is_finite() || len2 <= 0.0 || !radians.is_finite() {
            return None;
        }
        let unit = axis * (1.0 / sqrt_f32(len2));
        let half = radians * 0.5;
        let s = sin_f32(half);
        Some(Self::new(unit.x * s, unit.y * s, unit.z * s, cos_f32(half)))
    }

    /// Dot product.
    #[must_use]
    pub fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z + self.w * rhs.w
    }

    /// Squared length.
    #[must_use]
    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }

    /// Length.
    #[must_use]
    pub fn length(self) -> f32 {
        sqrt_f32(self.length_squared())
    }

    /// Normalizes, with zero and invalid values returning identity.
    #[must_use]
    pub fn normalized(self) -> Self {
        let len2 = self.length_squared();
        if !len2.is_finite() || len2 <= 0.0 {
            Self::identity()
        } else {
            self * (1.0 / sqrt_f32(len2))
        }
    }

    /// Conjugate.
    #[must_use]
    pub const fn conjugate(self) -> Self {
        Self::new(-self.x, -self.y, -self.z, self.w)
    }

    /// Multiplicative inverse.
    #[must_use]
    pub fn inverse(self) -> Self {
        let len2 = self.length_squared();
        if !len2.is_finite() || len2 <= 0.0 {
            Self::identity()
        } else {
            self.conjugate() * (1.0 / len2)
        }
    }

    /// Rotates a vector.
    #[must_use]
    pub fn rotate_vector(self, v: Vec3) -> Vec3 {
        let q = self.normalized();
        let u = Vec3::new(q.x, q.y, q.z);
        let uv = u.cross(v);
        let uuv = u.cross(uv);
        v + (uv * q.w + uuv) * 2.0
    }

    /// Converts to a 3x3 rotation matrix.
    #[must_use]
    pub fn to_matrix3(self) -> Matrix3x3 {
        Matrix3x3::from_quaternion(self)
    }

    /// Builds a quaternion from a rotation matrix.
    #[must_use]
    pub fn from_matrix3(m: Matrix3x3) -> Self {
        let trace = m.rows[0][0] + m.rows[1][1] + m.rows[2][2];
        if trace > 0.0 {
            let s = sqrt_f32(trace + 1.0) * 2.0;
            Self::new(
                (m.rows[2][1] - m.rows[1][2]) / s,
                (m.rows[0][2] - m.rows[2][0]) / s,
                (m.rows[1][0] - m.rows[0][1]) / s,
                0.25 * s,
            )
            .normalized()
        } else if m.rows[0][0] > m.rows[1][1] && m.rows[0][0] > m.rows[2][2] {
            let s = sqrt_f32(1.0 + m.rows[0][0] - m.rows[1][1] - m.rows[2][2]) * 2.0;
            Self::new(
                0.25 * s,
                (m.rows[0][1] + m.rows[1][0]) / s,
                (m.rows[0][2] + m.rows[2][0]) / s,
                (m.rows[2][1] - m.rows[1][2]) / s,
            )
            .normalized()
        } else if m.rows[1][1] > m.rows[2][2] {
            let s = sqrt_f32(1.0 + m.rows[1][1] - m.rows[0][0] - m.rows[2][2]) * 2.0;
            Self::new(
                (m.rows[0][1] + m.rows[1][0]) / s,
                0.25 * s,
                (m.rows[1][2] + m.rows[2][1]) / s,
                (m.rows[0][2] - m.rows[2][0]) / s,
            )
            .normalized()
        } else {
            let s = sqrt_f32(1.0 + m.rows[2][2] - m.rows[0][0] - m.rows[1][1]) * 2.0;
            Self::new(
                (m.rows[0][2] + m.rows[2][0]) / s,
                (m.rows[1][2] + m.rows[2][1]) / s,
                0.25 * s,
                (m.rows[1][0] - m.rows[0][1]) / s,
            )
            .normalized()
        }
    }

    /// Spherical interpolation along the shortest rotation arc.
    #[must_use]
    pub fn slerp(self, other: Self, alpha: f32) -> Self {
        let a = self.normalized();
        let mut b = other.normalized();
        let mut dot = a.dot(b);
        if dot < 0.0 {
            b = b * -1.0;
            dot = -dot;
        }
        if dot > 0.9995 {
            return (a + (b - a) * alpha).normalized();
        }
        let theta = libm::acosf(dot.clamp(-1.0, 1.0));
        let sin_theta = sin_f32(theta);
        if sin_theta.abs() <= f32::EPSILON {
            return a;
        }
        let wa = sin_f32((1.0 - alpha) * theta) / sin_theta;
        let wb = sin_f32(alpha * theta) / sin_theta;
        (a * wa + b * wb).normalized()
    }

    /// True when all components are finite.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite() && self.w.is_finite()
    }
}
impl Add for Quaternion {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(
            self.x + rhs.x,
            self.y + rhs.y,
            self.z + rhs.z,
            self.w + rhs.w,
        )
    }
}
impl Sub for Quaternion {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(
            self.x - rhs.x,
            self.y - rhs.y,
            self.z - rhs.z,
            self.w - rhs.w,
        )
    }
}
impl Mul<f32> for Quaternion {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs, self.w * rhs)
    }
}
impl Mul for Quaternion {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        Self::new(
            self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
            self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
        )
    }
}
impl Mul<Vec3> for Quaternion {
    type Output = Vec3;
    fn mul(self, rhs: Vec3) -> Vec3 {
        self.rotate_vector(rhs)
    }
}

