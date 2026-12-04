//! Three-by-three matrix implementation for the SAGE math compatibility layer.

use crate::{cos_f32, sin_f32, sqrt_f32};
use glam::Vec3;
use std::ops::{Add, Mul, Sub};

use super::Quaternion;

/// Three-by-three rotation/linear transform matrix matching `Matrix3x3`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix3x3 {
    pub(super) rows: [[f32; 3]; 3],
}

impl Default for Matrix3x3 {
    fn default() -> Self {
        Self::identity()
    }
}

impl Matrix3x3 {
    /// Creates a matrix from three rows.
    #[must_use]
    pub const fn from_rows(rows: [[f32; 3]; 3]) -> Self {
        Self { rows }
    }

    /// Creates a matrix from row vectors.
    #[must_use]
    pub fn from_vectors(x: Vec3, y: Vec3, z: Vec3) -> Self {
        Self::from_rows([[x.x, x.y, x.z], [y.x, y.y, y.z], [z.x, z.y, z.z]])
    }

    /// Creates a matrix from row-major scalar values.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        m11: f32,
        m12: f32,
        m13: f32,
        m21: f32,
        m22: f32,
        m23: f32,
        m31: f32,
        m32: f32,
        m33: f32,
    ) -> Self {
        Self::from_rows([[m11, m12, m13], [m21, m22, m23], [m31, m32, m33]])
    }

    /// Returns the identity matrix.
    #[must_use]
    pub const fn identity() -> Self {
        Self::new(1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0)
    }

    /// Returns a matrix with every element zero.
    #[must_use]
    pub const fn zero() -> Self {
        Self::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
    }

    /// Builds a rotation matrix from a non-zero axis and angle.
    #[must_use]
    pub fn from_axis_angle(axis: Vec3, radians: f32) -> Option<Self> {
        let len2 = axis.length_squared();
        if !len2.is_finite() || len2 <= 0.0 || !radians.is_finite() {
            return None;
        }
        let a = axis * (1.0 / sqrt_f32(len2));
        let (s, c) = (sin_f32(radians), cos_f32(radians));
        let t = 1.0 - c;
        Some(Self::new(
            t * a.x * a.x + c,
            t * a.x * a.y - s * a.z,
            t * a.x * a.z + s * a.y,
            t * a.x * a.y + s * a.z,
            t * a.y * a.y + c,
            t * a.y * a.z - s * a.x,
            t * a.x * a.z - s * a.y,
            t * a.y * a.z + s * a.x,
            t * a.z * a.z + c,
        ))
    }

    /// Builds a matrix from a quaternion.
    #[must_use]
    pub fn from_quaternion(rotation: Quaternion) -> Self {
        let normalized = rotation.normalized();
        let (q_x, q_y, q_z, q_w) = (normalized.x, normalized.y, normalized.z, normalized.w);
        Self::new(
            1.0 - 2.0 * (q_y * q_y + q_z * q_z),
            2.0 * (q_x * q_y - q_z * q_w),
            2.0 * (q_x * q_z + q_y * q_w),
            2.0 * (q_x * q_y + q_z * q_w),
            1.0 - 2.0 * (q_x * q_x + q_z * q_z),
            2.0 * (q_y * q_z - q_x * q_w),
            2.0 * (q_x * q_z - q_y * q_w),
            2.0 * (q_y * q_z + q_x * q_w),
            1.0 - 2.0 * (q_x * q_x + q_y * q_y),
        )
    }

    /// Returns a matrix row by index.
    #[must_use]
    pub fn row(self, index: usize) -> Option<Vec3> {
        self.rows.get(index).map(|r| Vec3::new(r[0], r[1], r[2]))
    }

    /// Returns an element by row and column.
    #[must_use]
    pub fn get(self, row: usize, column: usize) -> Option<f32> {
        self.rows.get(row).and_then(|r| r.get(column)).copied()
    }

    /// Returns the three basis columns.
    #[must_use]
    pub fn columns(self) -> [Vec3; 3] {
        [
            Vec3::new(self.rows[0][0], self.rows[1][0], self.rows[2][0]),
            Vec3::new(self.rows[0][1], self.rows[1][1], self.rows[2][1]),
            Vec3::new(self.rows[0][2], self.rows[1][2], self.rows[2][2]),
        ]
    }

    /// Returns the matrix transpose.
    #[must_use]
    pub const fn transpose(self) -> Self {
        Self::new(
            self.rows[0][0],
            self.rows[1][0],
            self.rows[2][0],
            self.rows[0][1],
            self.rows[1][1],
            self.rows[2][1],
            self.rows[0][2],
            self.rows[1][2],
            self.rows[2][2],
        )
    }

    /// Returns the determinant.
    #[must_use]
    pub fn determinant(self) -> f32 {
        let m = self.rows;
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    }

    /// Returns the inverse, or None for a singular/non-finite matrix.
    #[must_use]
    pub fn inverse(self) -> Option<Self> {
        let m = self.rows;
        let det = self.determinant();
        if !det.is_finite() || det.abs() <= f32::EPSILON {
            return None;
        }
        let inv = 1.0 / det;
        Some(Self::new(
            (m[1][1] * m[2][2] - m[1][2] * m[2][1]) * inv,
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * inv,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv,
            (m[1][2] * m[2][0] - m[1][0] * m[2][2]) * inv,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv,
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * inv,
            (m[1][0] * m[2][1] - m[1][1] * m[2][0]) * inv,
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * inv,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv,
        ))
    }

    /// Transforms a vector without applying translation.
    #[must_use]
    pub fn transform_vector(self, v: Vec3) -> Vec3 {
        Vec3::new(
            self.rows[0][0] * v.x + self.rows[0][1] * v.y + self.rows[0][2] * v.z,
            self.rows[1][0] * v.x + self.rows[1][1] * v.y + self.rows[1][2] * v.z,
            self.rows[2][0] * v.x + self.rows[2][1] * v.y + self.rows[2][2] * v.z,
        )
    }

    /// Rotation around X.
    #[must_use]
    pub fn rotation_x(r: f32) -> Self {
        let (s, c) = (sin_f32(r), cos_f32(r));
        Self::new(1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c)
    }

    /// Rotation around Y.
    #[must_use]
    pub fn rotation_y(r: f32) -> Self {
        let (s, c) = (sin_f32(r), cos_f32(r));
        Self::new(c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c)
    }

    /// Rotation around Z.
    #[must_use]
    pub fn rotation_z(r: f32) -> Self {
        let (s, c) = (sin_f32(r), cos_f32(r));
        Self::new(c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0)
    }

    /// Returns the X basis row.
    #[must_use]
    pub fn get_x_vector(self) -> Vec3 {
        self.row(0).unwrap_or(Vec3::ZERO)
    }

    /// Returns the Y basis row.
    #[must_use]
    pub fn get_y_vector(self) -> Vec3 {
        self.row(1).unwrap_or(Vec3::ZERO)
    }

    /// Returns the Z basis row.
    #[must_use]
    pub fn get_z_vector(self) -> Vec3 {
        self.row(2).unwrap_or(Vec3::ZERO)
    }

    /// Returns whether all matrix elements are finite.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.rows.iter().flatten().all(|value| value.is_finite())
    }

    /// Returns whether rows form an orthonormal basis within the supplied tolerance.
    #[must_use]
    pub fn is_orthogonal(self, epsilon: f32) -> bool {
        for i in 0..3 {
            let Some(row_i) = self.row(i) else {
                return false;
            };
            if (row_i.length_squared() - 1.0).abs() > epsilon {
                return false;
            }
            for j in (i + 1)..3 {
                let Some(row_j) = self.row(j) else {
                    return false;
                };
                if row_i.dot(row_j).abs() > epsilon {
                    return false;
                }
            }
        }
        true
    }

    /// Replaces this matrix with identity.
    pub fn make_identity(&mut self) {
        *self = Self::identity();
    }

    /// Applies a local X rotation.
    pub fn rotate_x(&mut self, radians: f32) {
        *self = *self * Self::rotation_x(radians);
    }

    /// Applies a local Y rotation.
    pub fn rotate_y(&mut self, radians: f32) {
        *self = *self * Self::rotation_y(radians);
    }

    /// Applies a local Z rotation.
    pub fn rotate_z(&mut self, radians: f32) {
        *self = *self * Self::rotation_z(radians);
    }

    /// Applies a world-space X rotation.
    pub fn pre_rotate_x(&mut self, radians: f32) {
        *self = Self::rotation_x(radians) * (*self);
    }

    /// Applies a world-space Y rotation.
    pub fn pre_rotate_y(&mut self, radians: f32) {
        *self = Self::rotation_y(radians) * (*self);
    }

    /// Applies a world-space Z rotation.
    pub fn pre_rotate_z(&mut self, radians: f32) {
        *self = Self::rotation_z(radians) * (*self);
    }

    /// Multiplies two matrices.
    #[must_use]
    pub fn multiply(self, rhs: Self) -> Self {
        self * rhs
    }
}

impl Mul<Vec3> for Matrix3x3 {
    type Output = Vec3;
    fn mul(self, rhs: Vec3) -> Vec3 {
        self.transform_vector(rhs)
    }
}
impl Mul for Matrix3x3 {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        let mut out = Self::zero();
        for row in 0..3 {
            for col in 0..3 {
                out.rows[row][col] = self.rows[row][0] * rhs.rows[0][col]
                    + self.rows[row][1] * rhs.rows[1][col]
                    + self.rows[row][2] * rhs.rows[2][col];
            }
        }
        out
    }
}
impl Add for Matrix3x3 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        let mut out = Self::zero();
        for r in 0..3 {
            for c in 0..3 {
                out.rows[r][c] = self.rows[r][c] + rhs.rows[r][c];
            }
        }
        out
    }
}
impl Sub for Matrix3x3 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        let mut out = Self::zero();
        for r in 0..3 {
            for c in 0..3 {
                out.rows[r][c] = self.rows[r][c] - rhs.rows[r][c];
            }
        }
        out
    }
}
impl Mul<f32> for Matrix3x3 {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self {
        let mut out = self;
        for row in &mut out.rows {
            for value in row {
                *value *= rhs;
            }
        }
        out
    }
}

