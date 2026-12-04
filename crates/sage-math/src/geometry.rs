//! Bounding-volume primitives used by SAGE world and collision code.

use crate::{Vec3, sqrt_f32};

/// Axis-aligned bounding box (`AABox`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// Inclusive minimum corner.
    pub min: Vec3,
    /// Inclusive maximum corner.
    pub max: Vec3,
}

impl Aabb {
    /// Creates a box when every minimum component is no greater than its maximum.
    #[must_use]
    pub fn new(min: Vec3, max: Vec3) -> Option<Self> {
        (min.x <= max.x && min.y <= max.y && min.z <= max.z).then_some(Self { min, max })
    }

    /// Returns the box center.
    #[must_use]
    pub fn center(self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    /// Returns the box half-size on each axis.
    #[must_use]
    pub fn half_extents(self) -> Vec3 {
        (self.max - self.min) * 0.5
    }

    /// Tests whether a point lies inside or on the box.
    #[must_use]
    pub fn contains(self, point: Vec3) -> bool {
        point.cmpge(self.min).all() && point.cmple(self.max).all()
    }

    /// Tests inclusive overlap with another axis-aligned box.
    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        self.min.cmple(other.max).all() && self.max.cmpge(other.min).all()
    }
}

/// Compatibility spelling used by `WWMath`.
pub type AABox = Aabb;

/// A sphere represented by its center and radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sphere {
    /// Sphere center.
    pub center: Vec3,
    /// Non-negative radius.
    pub radius: f32,
}

impl Sphere {
    /// Creates a sphere when the radius is finite and non-negative.
    #[must_use]
    pub fn new(center: Vec3, radius: f32) -> Option<Self> {
        (radius.is_finite() && radius >= 0.0).then_some(Self { center, radius })
    }

    /// Tests sphere overlap using squared distances (no platform sqrt).
    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        let radii = self.radius + other.radius;
        self.center.distance_squared(other.center) <= radii * radii
    }

    /// Tests intersection with an axis-aligned box.
    #[must_use]
    pub fn intersects_aabb(self, bounds: Aabb) -> bool {
        let closest = self.center.clamp(bounds.min, bounds.max);
        self.center.distance_squared(closest) <= self.radius * self.radius
    }
}

/// A normalized plane using the equation normal dot point plus distance equals zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    /// Unit-length plane normal.
    pub normal: Vec3,
    /// Signed plane offset.
    pub distance: f32,
}

impl Plane {
    /// Builds a plane from a point and a non-zero normal.
    #[must_use]
    pub fn from_point_normal(point: Vec3, normal: Vec3) -> Option<Self> {
        let length_squared = normal.length_squared();
        if !length_squared.is_finite() || length_squared <= 0.0 {
            return None;
        }
        let inverse_length = 1.0 / sqrt_f32(length_squared);
        let unit_normal = normal * inverse_length;
        Some(Self {
            normal: unit_normal,
            distance: -unit_normal.dot(point),
        })
    }

    /// Returns the signed distance from a point to this normalized plane.
    #[must_use]
    pub fn signed_distance(self, point: Vec3) -> f32 {
        self.normal.dot(point) + self.distance
    }
}

/// Oriented box represented by three orthonormal axes and half-extents.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obb {
    /// Box center.
    pub center: Vec3,
    /// Half-size along each local axis.
    pub half_extents: Vec3,
    /// Local X, Y, and Z axes in world space.
    pub axes: [Vec3; 3],
}

/// Compatibility spelling used by `WWMath`.
pub type OBBox = Obb;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aabb_inclusive_containment_and_overlap() {
        let a = Aabb::new(Vec3::ZERO, Vec3::ONE).unwrap();
        let touching = Aabb::new(Vec3::ONE, Vec3::splat(2.0)).unwrap();
        let separated = Aabb::new(Vec3::splat(2.0), Vec3::splat(3.0)).unwrap();

        assert!(a.contains(Vec3::ONE));
        assert!(a.intersects(touching));
        assert!(!a.intersects(separated));
    }

    #[test]
    fn sphere_intersections_use_squared_distance() {
        let sphere = Sphere::new(Vec3::ZERO, 1.0).unwrap();
        let touching = Sphere::new(Vec3::new(2.0, 0.0, 0.0), 1.0).unwrap();
        let outside = Sphere::new(Vec3::new(2.01, 0.0, 0.0), 1.0).unwrap();
        // The nearest point is (0.5, 0.5, 0.5), within the unit sphere.
        let bounds = Aabb::new(Vec3::splat(0.5), Vec3::ONE).unwrap();

        assert!(sphere.intersects(touching));
        assert!(!sphere.intersects(outside));
        assert!(sphere.intersects_aabb(bounds));
    }

    #[test]
    fn plane_normal_is_normalized() {
        let plane = Plane::from_point_normal(
            Vec3::new(0.0, 0.0, 2.0),
            Vec3::new(0.0, 0.0, 4.0),
        )
        .unwrap();

        assert_eq!(plane.normal, Vec3::Z);
        assert_eq!(plane.signed_distance(Vec3::new(0.0, 0.0, 5.0)), 3.0);
        assert!(Plane::from_point_normal(Vec3::ZERO, Vec3::ZERO).is_none());
    }
}
