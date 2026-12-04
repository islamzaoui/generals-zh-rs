//! WWMath matrix and quaternion types.
//!
//! Ported from: Core/Libraries/Source/WWVegas/WWMath/matrix3.h,
//! matrix3d.h, and quat.h. Matrix storage is row-major; vectors are
//! transformed as column vectors, with affine translation in the fourth column.

use crate::{cos_f32, sin_f32, sqrt_f32};
use glam::Vec3;
use std::ops::{Add, Mul, Sub};

/// Three-by-three rotation/linear transform matrix matching Matrix3x3.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix3x3 {
    rows: [[f32; 3]; 3],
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

/// Three-by-four affine transform matching the original Matrix3D storage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix3D {
    rows: [[f32; 4]; 3],
}
impl Default for Matrix3D {
    fn default() -> Self {
        Self::identity()
    }
}

impl Matrix3D {
    /// Creates an affine transform from three rows.
    #[must_use]
    pub const fn from_rows(rows: [[f32; 4]; 3]) -> Self {
        Self { rows }
    }

    /// Identity affine transform.
    #[must_use]
    pub const fn identity() -> Self {
        Self::from_rows([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ])
    }

    /// Combines a linear transform and translation.
    #[must_use]
    pub fn from_rotation_translation(rotation: Matrix3x3, translation: Vec3) -> Self {
        let mut rows = [[0.0; 4]; 3];
        for r in 0..3 {
            for c in 0..3 {
                rows[r][c] = rotation.rows[r][c];
            }
        }
        rows[0][3] = translation.x;
        rows[1][3] = translation.y;
        rows[2][3] = translation.z;
        Self::from_rows(rows)
    }

    /// Creates a translation-only transform.
    #[must_use]
    pub fn from_translation(translation: Vec3) -> Self {
        Self::from_rotation_translation(Matrix3x3::identity(), translation)
    }

    /// Creates a transform from an axis-angle rotation and translation.
    #[must_use]
    pub fn from_axis_angle(axis: Vec3, radians: f32, translation: Vec3) -> Option<Self> {
        Some(Self::from_rotation_translation(
            Matrix3x3::from_axis_angle(axis, radians)?,
            translation,
        ))
    }

    /// Creates a transform from a quaternion and translation.
    #[must_use]
    pub fn from_quaternion(rotation: Quaternion, translation: Vec3) -> Self {
        Self::from_rotation_translation(rotation.to_matrix3(), translation)
    }

    /// Returns an indexed row.
    #[must_use]
    pub fn row(self, index: usize) -> Option<[f32; 4]> {
        self.rows.get(index).copied()
    }

    /// Returns the upper-left linear matrix.
    #[must_use]
    pub fn linear(self) -> Matrix3x3 {
        Matrix3x3::from_rows([
            [self.rows[0][0], self.rows[0][1], self.rows[0][2]],
            [self.rows[1][0], self.rows[1][1], self.rows[1][2]],
            [self.rows[2][0], self.rows[2][1], self.rows[2][2]],
        ])
    }

    /// Returns the translation component.
    #[must_use]
    pub fn translation(self) -> Vec3 {
        Vec3::new(self.rows[0][3], self.rows[1][3], self.rows[2][3])
    }

    /// Sets the translation component.
    pub fn set_translation(&mut self, value: Vec3) {
        self.rows[0][3] = value.x;
        self.rows[1][3] = value.y;
        self.rows[2][3] = value.z;
    }

    /// Transforms a point, including translation.
    #[must_use]
    pub fn transform_point(self, p: Vec3) -> Vec3 {
        self.linear() * p + self.translation()
    }

    /// Transforms a direction, excluding translation.
    #[must_use]
    pub fn transform_vector(self, v: Vec3) -> Vec3 {
        self.linear() * v
    }

    /// Appends a world-space translation.
    pub fn translate(&mut self, delta: Vec3) {
        self.set_translation(self.translation() + delta);
    }

    /// Replaces this transform with identity.
    pub fn make_identity(&mut self) {
        *self = Self::identity();
    }

    /// Scales the local X, Y and Z basis columns independently.
    pub fn scale(&mut self, x: f32, y: f32, z: f32) {
        for row in 0..3 {
            self.rows[row][0] *= x;
            self.rows[row][1] *= y;
            self.rows[row][2] *= z;
        }
    }

    /// Uniformly scales the linear part.
    pub fn scale_uniform(&mut self, value: f32) {
        self.scale(value, value, value);
    }

    /// Applies a local X rotation.
    pub fn rotate_x(&mut self, radians: f32) {
        *self = self.multiply(Self::from_rotation_translation(
            Matrix3x3::rotation_x(radians),
            Vec3::ZERO,
        ));
    }

    /// Applies a local Y rotation.
    pub fn rotate_y(&mut self, radians: f32) {
        *self = self.multiply(Self::from_rotation_translation(
            Matrix3x3::rotation_y(radians),
            Vec3::ZERO,
        ));
    }

    /// Applies a local Z rotation.
    pub fn rotate_z(&mut self, radians: f32) {
        *self = self.multiply(Self::from_rotation_translation(
            Matrix3x3::rotation_z(radians),
            Vec3::ZERO,
        ));
    }

    /// Applies a world-space X rotation.
    pub fn pre_rotate_x(&mut self, radians: f32) {
        *self = Self::from_rotation_translation(Matrix3x3::rotation_x(radians), Vec3::ZERO)
            .multiply(*self);
    }

    /// Applies a world-space Y rotation.
    pub fn pre_rotate_y(&mut self, radians: f32) {
        *self = Self::from_rotation_translation(Matrix3x3::rotation_y(radians), Vec3::ZERO)
            .multiply(*self);
    }

    /// Applies a world-space Z rotation.
    pub fn pre_rotate_z(&mut self, radians: f32) {
        *self = Self::from_rotation_translation(Matrix3x3::rotation_z(radians), Vec3::ZERO)
            .multiply(*self);
    }

    /// Multiplies this transform by another on the left (A * self).
    pub fn pre_mul(&mut self, left: Self) {
        *self = left.multiply(*self);
    }

    /// Multiplies this transform by another on the right (self * B).
    pub fn post_mul(&mut self, right: Self) {
        *self = self.multiply(right);
    }

    /// Returns whether every matrix component is finite.
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.rows.iter().flatten().all(|value| value.is_finite())
    }

    /// Returns the inverse affine transform, or None for a singular linear part.
    #[must_use]
    pub fn inverse(self) -> Option<Self> {
        let linear = self.linear().inverse()?;
        Some(Self::from_rotation_translation(
            linear,
            -(linear * self.translation()),
        ))
    }

    /// Multiplies affine transforms in left-to-right transform order.
    #[must_use]
    pub fn multiply(self, rhs: Self) -> Self {
        let linear = self.linear() * rhs.linear();
        let translation = self.transform_vector(rhs.translation()) + self.translation();
        Self::from_rotation_translation(linear, translation)
    }

    /// Embeds this affine transform into a 4x4 glam matrix.
    #[must_use]
    pub fn to_mat4(self) -> glam::Mat4 {
        glam::Mat4::from_cols(
            glam::Vec4::new(self.rows[0][0], self.rows[1][0], self.rows[2][0], 0.0),
            glam::Vec4::new(self.rows[0][1], self.rows[1][1], self.rows[2][1], 0.0),
            glam::Vec4::new(self.rows[0][2], self.rows[1][2], self.rows[2][2], 0.0),
            glam::Vec4::new(self.rows[0][3], self.rows[1][3], self.rows[2][3], 1.0),
        )
    }
}
impl Mul for Matrix3D {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        self.multiply(rhs)
    }
}
impl Mul<Vec3> for Matrix3D {
    type Output = Vec3;
    fn mul(self, rhs: Vec3) -> Vec3 {
        self.transform_point(rhs)
    }
}

/// Unit-rotation quaternion matching the original Quaternion class.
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

#[cfg(test)]
mod tests {
    use super::{Matrix3D, Matrix3x3, Quaternion};
    use glam::Vec3;

    #[test]
    fn matrix3_inverse_transpose_and_vector_transform_are_consistent() {
        let m = Matrix3x3::new(2.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 4.0);
        assert_eq!(m.determinant(), 24.0);
        let inv = m.inverse().unwrap();
        let v = m * (inv * Vec3::new(2.0, 3.0, 4.0));
        assert!((v.distance(Vec3::new(2.0, 3.0, 4.0))) < 1.0e-6);
        assert_eq!(m.transpose(), m);
    }

    #[test]
    fn affine_matrix_composes_and_inverts_transforms() {
        let rotation = Matrix3x3::rotation_z(std::f32::consts::FRAC_PI_2);
        let transform = Matrix3D::from_rotation_translation(rotation, Vec3::new(5.0, 0.0, 0.0));
        let point = transform * Vec3::X;
        assert!((point.distance(Vec3::new(5.0, 1.0, 0.0))) < 1.0e-6);
        assert!((transform.inverse().unwrap() * point).distance(Vec3::X) < 1.0e-6);
    }

    #[test]
    fn quaternion_rotation_slerp_and_matrix_round_trip_work() {
        let q = Quaternion::from_axis_angle(Vec3::Z, std::f32::consts::FRAC_PI_2).unwrap();
        assert!((q.rotate_vector(Vec3::X).distance(Vec3::Y)) < 1.0e-6);
        let reconstructed = Quaternion::from_matrix3(q.to_matrix3());
        assert!((reconstructed.rotate_vector(Vec3::X).distance(Vec3::Y)) < 1.0e-6);
        assert!((Quaternion::identity().slerp(q, 0.5).length() - 1.0).abs() < 1.0e-6);
    }
}
