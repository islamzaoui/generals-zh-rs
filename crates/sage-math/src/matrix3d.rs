//! Three-by-four affine matrix implementation.

use glam::Vec3;
use std::ops::Mul;

use super::{Matrix3x3, Quaternion};

/// Three-by-four affine transform matching the original `Matrix3D` storage.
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
        for (target_row, source_row) in rows.iter_mut().zip(rotation.rows.iter()) {
            target_row[..3].copy_from_slice(source_row);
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

