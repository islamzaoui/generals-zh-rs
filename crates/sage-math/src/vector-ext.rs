//! `WWMath`-compatible helper methods for glam vector storage types.
//! Ported from: `Core/Libraries/Source/WWVegas/WWMath/vector2.h`,
//! `vector3.h`, and `vector4.h`.

use crate::{cos_f32, sin_f32, sqrt_f32};
use glam::{Vec2, Vec3, Vec4};

/// `WWMath` operations for two-dimensional vectors.
pub trait Vector2Ext: Sized {
    /// Squared Euclidean length.
    fn length_squared_ww(self) -> f32;
    /// Deterministic Euclidean length.
    fn length_ww(self) -> f32;
    /// Approximate length.
    fn quick_length_ww(self) -> f32;
    /// Dot product.
    fn dot_ww(self, other: Self) -> f32;
    /// Perpendicular dot product.
    fn perp_dot(self, other: Self) -> f32;
    /// Counter-clockwise rotation.
    #[must_use]
    fn rotate_ww(self, radians: f32) -> Self;
    /// Normalizes, leaving zero unchanged.
    #[must_use]
    fn normalized_ww(self) -> Self;
    /// True when both components are finite.
    fn is_valid_ww(&self) -> bool;
    /// Euclidean distance.
    fn distance_ww(self, other: Self) -> f32;
    /// Approximate distance.
    fn quick_distance_ww(self, other: Self) -> f32;
    /// Linear interpolation.
    #[must_use]
    fn lerp_ww(self, other: Self, alpha: f32) -> Self;
    /// Caps absolute values to per-component limits.
    #[must_use]
    fn cap_absolute_to(self, limit: Self) -> Self;
    /// Returns component-wise minimum.
    #[must_use]
    fn update_min(self, other: Self) -> Self;
    /// Returns component-wise maximum.
    #[must_use]
    fn update_max(self, other: Self) -> Self;
    /// Scales X and Y independently.
    #[must_use]
    fn scale_components(self, x: f32, y: f32) -> Self;
    /// Rotate toward a normalized target; returns (vector, reached, `positive_turn`).
    #[must_use]
    fn rotate_towards(self, target: Self, max_radians: f32) -> (Self, bool, bool);
}

impl Vector2Ext for Vec2 {
    fn length_squared_ww(self) -> f32 {
        self.x * self.x + self.y * self.y
    }
    fn length_ww(self) -> f32 {
        sqrt_f32(self.length_squared_ww())
    }
    fn quick_length_ww(self) -> f32 {
        self.quick_distance_ww(Vec2::ZERO)
    }
    fn dot_ww(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y
    }
    fn perp_dot(self, rhs: Self) -> f32 {
        self.x * -rhs.y + self.y * rhs.x
    }
    fn rotate_ww(self, radians: f32) -> Self {
        let (s, c) = (sin_f32(radians), cos_f32(radians));
        Self::new(self.x * c + self.y * -s, self.x * s + self.y * c)
    }
    fn normalized_ww(self) -> Self {
        let len2 = self.length_squared_ww();
        if len2 == 0.0 {
            self
        } else {
            self * (1.0 / sqrt_f32(len2))
        }
    }
    fn is_valid_ww(&self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
    fn distance_ww(self, rhs: Self) -> f32 {
        (self - rhs).length_ww()
    }
    fn quick_distance_ww(self, rhs: Self) -> f32 {
        let d = (self - rhs).abs();
        d.max_element() + 0.5 * d.min_element()
    }
    fn lerp_ww(self, rhs: Self, alpha: f32) -> Self {
        self + (rhs - self) * alpha
    }
    fn cap_absolute_to(self, limit: Self) -> Self {
        self.clamp(-limit.abs(), limit.abs())
    }
    fn update_min(self, rhs: Self) -> Self {
        self.min(rhs)
    }
    fn update_max(self, rhs: Self) -> Self {
        self.max(rhs)
    }
    fn scale_components(self, x: f32, y: f32) -> Self {
        Self::new(self.x * x, self.y * y)
    }
    fn rotate_towards(self, target: Self, max_radians: f32) -> (Self, bool, bool) {
        let positive = target.perp_dot(self) > 0.0;
        if self.dot_ww(target) >= cos_f32(max_radians) {
            (target, true, positive)
        } else {
            let angle = if positive { max_radians } else { -max_radians };
            (self.rotate_ww(angle), false, positive)
        }
    }
}

/// `WWMath` operations for three-dimensional vectors.
pub trait Vector3Ext: Sized {
    /// Squared Euclidean length.
    fn length_squared_ww(self) -> f32;
    /// Deterministic Euclidean length.
    fn length_ww(self) -> f32;
    /// Approximate length.
    fn quick_length_ww(self) -> f32;
    /// Dot product.
    fn dot_ww(self, other: Self) -> f32;
    /// Cross product.
    #[must_use]
    fn cross_ww(self, other: Self) -> Self;
    /// Normalizes, leaving zero unchanged.
    #[must_use]
    fn normalized_ww(self) -> Self;
    /// Rotation around X.
    #[must_use]
    fn rotate_x_ww(self, radians: f32) -> Self;
    /// Rotation around Y.
    #[must_use]
    fn rotate_y_ww(self, radians: f32) -> Self;
    /// Rotation around Z.
    #[must_use]
    fn rotate_z_ww(self, radians: f32) -> Self;
    /// True when all components are finite.
    fn is_valid_ww(&self) -> bool;
    /// Euclidean distance.
    fn distance_ww(self, other: Self) -> f32;
    /// Approximate distance.
    fn quick_distance_ww(self, other: Self) -> f32;
    /// Caps absolute components to per-component extents.
    #[must_use]
    fn cap_absolute_to(self, limit: Self) -> Self;
    /// Component-wise scale.
    #[must_use]
    fn scale_components(self, scale: Self) -> Self;
    /// Component-wise minimum.
    #[must_use]
    fn update_min(self, other: Self) -> Self;
    /// Component-wise maximum.
    #[must_use]
    fn update_max(self, other: Self) -> Self;
    /// Linear interpolation.
    #[must_use]
    fn lerp_ww(self, other: Self, alpha: f32) -> Self;
    /// X coordinate at Y along a segment.
    fn find_x_at_y(y: f32, p0: Self, p1: Self) -> f32;
    /// X coordinate at Z along a segment.
    fn find_x_at_z(z: f32, p0: Self, p1: Self) -> f32;
    /// Y coordinate at X along a segment.
    fn find_y_at_x(x: f32, p0: Self, p1: Self) -> f32;
    /// Y coordinate at Z along a segment.
    fn find_y_at_z(z: f32, p0: Self, p1: Self) -> f32;
    /// Z coordinate at X along a segment.
    fn find_z_at_x(x: f32, p0: Self, p1: Self) -> f32;
    /// Z coordinate at Y along a segment.
    fn find_z_at_y(y: f32, p0: Self, p1: Self) -> f32;
}

impl Vector3Ext for Vec3 {
    fn length_squared_ww(self) -> f32 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }
    fn length_ww(self) -> f32 {
        sqrt_f32(self.length_squared_ww())
    }
    fn quick_length_ww(self) -> f32 {
        self.quick_distance_ww(Vec3::ZERO)
    }
    fn dot_ww(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }
    fn cross_ww(self, rhs: Self) -> Self {
        Self::new(
            self.y * rhs.z - self.z * rhs.y,
            self.z * rhs.x - self.x * rhs.z,
            self.x * rhs.y - self.y * rhs.x,
        )
    }
    fn normalized_ww(self) -> Self {
        let len2 = self.length_squared_ww();
        if len2 == 0.0 {
            self
        } else {
            self * (1.0 / sqrt_f32(len2))
        }
    }
    fn rotate_x_ww(self, r: f32) -> Self {
        let (s, c) = (sin_f32(r), cos_f32(r));
        Self::new(self.x, c * self.y - s * self.z, s * self.y + c * self.z)
    }
    fn rotate_y_ww(self, r: f32) -> Self {
        let (s, c) = (sin_f32(r), cos_f32(r));
        Self::new(c * self.x + s * self.z, self.y, -s * self.x + c * self.z)
    }
    fn rotate_z_ww(self, r: f32) -> Self {
        let (s, c) = (sin_f32(r), cos_f32(r));
        Self::new(c * self.x - s * self.y, s * self.x + c * self.y, self.z)
    }
    fn is_valid_ww(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
    fn distance_ww(self, rhs: Self) -> f32 {
        (self - rhs).length_ww()
    }
    fn quick_distance_ww(self, rhs: Self) -> f32 {
        let d = (self - rhs).abs();
        let largest = d.max_element();
        let smallest = d.min_element();
        let middle = d.x + d.y + d.z - largest - smallest;
        largest + middle * 0.375 + smallest * 0.1875
    }
    fn cap_absolute_to(self, limit: Self) -> Self {
        self.clamp(-limit.abs(), limit.abs())
    }
    fn scale_components(self, scale: Self) -> Self {
        Self::new(self.x * scale.x, self.y * scale.y, self.z * scale.z)
    }
    fn update_min(self, rhs: Self) -> Self {
        self.min(rhs)
    }
    fn update_max(self, rhs: Self) -> Self {
        self.max(rhs)
    }
    fn lerp_ww(self, rhs: Self, alpha: f32) -> Self {
        self + (rhs - self) * alpha
    }
    fn find_x_at_y(y: f32, p0: Self, p1: Self) -> f32 {
        p0.x + (y - p0.y) * ((p1.x - p0.x) / (p1.y - p0.y))
    }
    fn find_x_at_z(z: f32, p0: Self, p1: Self) -> f32 {
        p0.x + (z - p0.z) * ((p1.x - p0.x) / (p1.z - p0.z))
    }
    fn find_y_at_x(x: f32, p0: Self, p1: Self) -> f32 {
        p0.y + (x - p0.x) * ((p1.y - p0.y) / (p1.x - p0.x))
    }
    fn find_y_at_z(z: f32, p0: Self, p1: Self) -> f32 {
        p0.y + (z - p0.z) * ((p1.y - p0.y) / (p1.z - p0.z))
    }
    fn find_z_at_x(x: f32, p0: Self, p1: Self) -> f32 {
        p0.z + (x - p0.x) * ((p1.z - p0.z) / (p1.x - p0.x))
    }
    fn find_z_at_y(y: f32, p0: Self, p1: Self) -> f32 {
        p0.z + (y - p0.y) * ((p1.z - p0.z) / (p1.y - p0.y))
    }
}

/// `WWMath` operations for four-dimensional vectors.
pub trait Vector4Ext: Sized {
    /// Squared Euclidean length.
    fn length_squared_ww(self) -> f32;
    /// Deterministic Euclidean length.
    fn length_ww(self) -> f32;
    /// Dot product.
    fn dot_ww(self, other: Self) -> f32;
    /// Normalizes, leaving zero unchanged.
    #[must_use]
    fn normalized_ww(self) -> Self;
    /// True when all components are finite.
    fn is_valid_ww(&self) -> bool;
    /// Linear interpolation.
    #[must_use]
    fn lerp_ww(self, other: Self, alpha: f32) -> Self;
}

impl Vector4Ext for Vec4 {
    fn length_squared_ww(self) -> f32 {
        self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w
    }
    fn length_ww(self) -> f32 {
        sqrt_f32(self.length_squared_ww())
    }
    fn dot_ww(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z + self.w * rhs.w
    }
    fn normalized_ww(self) -> Self {
        let len2 = self.length_squared_ww();
        if len2 == 0.0 {
            self
        } else {
            self * (1.0 / sqrt_f32(len2))
        }
    }
    fn is_valid_ww(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite() && self.w.is_finite()
    }
    fn lerp_ww(self, rhs: Self, alpha: f32) -> Self {
        self + (rhs - self) * alpha
    }
}

#[cfg(test)]
mod tests {
    use super::{Vector2Ext, Vector3Ext, Vector4Ext};
    use glam::{Vec2, Vec3, Vec4};

    #[test]
    fn vector2_rotation_perp_dot_and_lerp_follow_wwmath() {
        let rotated = Vec2::X.rotate_ww(std::f32::consts::FRAC_PI_2);
        assert!(rotated.x.abs() < 1.0e-6);
        assert!((rotated.y - 1.0).abs() < 1.0e-6);
        assert_eq!(Vec2::X.perp_dot(Vec2::Y), 1.0);
        assert_eq!(Vec2::ZERO.lerp_ww(Vec2::ONE, 0.5), Vec2::splat(0.5));
    }

    #[test]
    fn vector3_rotations_cross_and_coordinate_interpolation_work() {
        assert_eq!(Vec3::X.cross_ww(Vec3::Y), Vec3::Z);
        let rotated = Vec3::Y.rotate_x_ww(std::f32::consts::FRAC_PI_2);
        assert!(rotated.distance(Vec3::Z) < 1.0e-6);
        assert_eq!(
            Vec3::find_x_at_y(1.0, Vec3::ZERO, Vec3::new(2.0, 2.0, 0.0)),
            1.0
        );
    }

    #[test]
    fn vector4_normalization_and_validity_are_checked() {
        let normalized = Vec4::new(0.0, 3.0, 0.0, 4.0).normalized_ww();
        assert!((normalized.y - 0.6).abs() < 1.0e-6);
        assert!((normalized.w - 0.8).abs() < 1.0e-6);
        assert!(!Vec4::new(0.0, 0.0, f32::NAN, 1.0).is_valid_ww());
    }
}
