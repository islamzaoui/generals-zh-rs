//! Plane and oriented-box collision primitives.

use glam::Vec3;

use crate::{Matrix3D, sqrt_f32};
use super::bounds::is_finite_vec3;
use super::{Aabb, Sphere};

/// Plane classification result for a point or segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaneSide {
    /// Entirely in front of the plane.
    Front,
    /// Entirely behind the plane.
    Back,
    /// On the plane.
    On,
    /// Segment crosses the plane.
    Intersect,
}

/// A normalized plane using normal dot point plus distance equals zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    /// Unit-length plane normal.
    pub normal: Vec3,
    /// Signed plane offset.
    pub distance: f32,
}

impl Plane {
    /// Builds a normalized plane from a point and non-zero normal.
    #[must_use]
    pub fn from_point_normal(point: Vec3, normal: Vec3) -> Option<Self> {
        let length_squared = normal.length_squared();
        if !length_squared.is_finite() || length_squared <= 0.0 || !is_finite_vec3(point) {
            return None;
        }
        let unit = normal * (1.0 / sqrt_f32(length_squared));
        Some(Self {
            normal: unit,
            distance: -unit.dot(point),
        })
    }

    /// Builds a plane through three points.
    #[must_use]
    pub fn from_points(p0: Vec3, p1: Vec3, p2: Vec3) -> Option<Self> {
        Self::from_point_normal(p0, (p1 - p0).cross(p2 - p0))
    }

    /// Signed distance from a point.
    #[must_use]
    pub fn signed_distance(self, point: Vec3) -> f32 {
        self.normal.dot(point) + self.distance
    }

    /// Classifies a point using a caller-supplied tolerance.
    #[must_use]
    pub fn classify_point(self, point: Vec3, epsilon: f32) -> PlaneSide {
        let distance = self.signed_distance(point);
        if distance > epsilon {
            PlaneSide::Front
        } else if distance < -epsilon {
            PlaneSide::Back
        } else {
            PlaneSide::On
        }
    }

    /// Classifies the segment formed by two points and writes the crossing parameter.
    #[must_use]
    pub fn classify_segment(self, p0: Vec3, p1: Vec3, epsilon: f32) -> (PlaneSide, Option<f32>) {
        let a = self.signed_distance(p0);
        let b = self.signed_distance(p1);
        if a > epsilon && b > epsilon {
            return (PlaneSide::Front, None);
        }
        if a < -epsilon && b < -epsilon {
            return (PlaneSide::Back, None);
        }
        if a.abs() <= epsilon && b.abs() <= epsilon {
            return (PlaneSide::On, None);
        }
        let denominator = a - b;
        if denominator.abs() <= f32::EPSILON {
            return (PlaneSide::On, None);
        }
        (PlaneSide::Intersect, Some(a / denominator))
    }

    /// True when a point is strictly in front.
    #[must_use]
    pub fn in_front(self, point: Vec3) -> bool {
        self.signed_distance(point) > 0.0
    }

    /// True when a sphere lies entirely behind the plane.
    #[must_use]
    pub fn sphere_behind(self, sphere: Sphere) -> bool {
        self.signed_distance(sphere.center) < -sphere.radius
    }

    /// True when the sphere is in front of or intersects the plane.
    #[must_use]
    pub fn sphere_in_front_or_intersecting(self, sphere: Sphere) -> bool {
        self.signed_distance(sphere.center) >= -sphere.radius
    }

    /// Computes the intersection line of two non-parallel planes.
    #[must_use]
    pub fn intersect_planes(self, other: Self) -> Option<(Vec3, Vec3)> {
        let direction = self.normal.cross(other.normal);
        let denominator = direction.length_squared();
        if denominator <= f32::EPSILON {
            return None;
        }
        let point = (other.distance * self.normal - self.distance * other.normal).cross(direction)
            / denominator;
        Some((direction / sqrt_f32(denominator), point))
    }
}

/// Oriented box represented by center, half-extents, and orthonormal world axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obb {
    /// Box center.
    pub center: Vec3,
    /// Half-size along each local axis.
    pub half_extents: Vec3,
    /// Local X, Y, and Z unit axes in world space.
    pub axes: [Vec3; 3],
}

impl Obb {
    /// Creates an oriented box after validating extents and axis vectors.
    #[must_use]
    pub fn new(center: Vec3, half_extents: Vec3, axes: [Vec3; 3]) -> Option<Self> {
        if !is_finite_vec3(center)
            || !is_finite_vec3(half_extents)
            || !half_extents.cmpge(Vec3::ZERO).all()
        {
            return None;
        }
        if axes
            .iter()
            .any(|axis| !is_finite_vec3(*axis) || (axis.length_squared() - 1.0).abs() > 1.0e-3)
        {
            return None;
        }
        for i in 0..3 {
            for j in (i + 1)..3 {
                if axes[i].dot(axes[j]).abs() > 1.0e-3 {
                    return None;
                }
            }
        }
        Some(Self {
            center,
            half_extents,
            axes,
        })
    }

    /// Creates a world-axis-aligned oriented box.
    #[must_use]
    pub fn axis_aligned(bounds: Aabb) -> Self {
        Self {
            center: bounds.center(),
            half_extents: bounds.half_extents(),
            axes: [Vec3::X, Vec3::Y, Vec3::Z],
        }
    }

    /// Projects the oriented box onto an axis.
    #[must_use]
    pub fn project_to_axis(self, axis: Vec3) -> f32 {
        self.half_extents.x * self.axes[0].dot(axis).abs()
            + self.half_extents.y * self.axes[1].dot(axis).abs()
            + self.half_extents.z * self.axes[2].dot(axis).abs()
    }

    /// Computes a point where each parameter is in [-1, 1].
    #[must_use]
    pub fn compute_point(self, params: Vec3) -> Vec3 {
        self.center
            + self.axes[0] * (params.x * self.half_extents.x)
            + self.axes[1] * (params.y * self.half_extents.y)
            + self.axes[2] * (params.z * self.half_extents.z)
    }

    /// Computes the enclosing axis-aligned half-extent.
    #[must_use]
    pub fn axis_aligned_extent(self) -> Vec3 {
        self.axes[0].abs() * self.half_extents.x
            + self.axes[1].abs() * self.half_extents.y
            + self.axes[2].abs() * self.half_extents.z
    }

    /// Converts to an enclosing axis-aligned box.
    #[must_use]
    pub fn to_aabb(self) -> Aabb {
        let extent = self.axis_aligned_extent();
        Aabb {
            min: self.center - extent,
            max: self.center + extent,
        }
    }

    /// Tests intersection using the separating-axis theorem (15 candidate axes).
    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        let mut rotation = [[0.0_f32; 3]; 3];
        let mut absolute = [[0.0_f32; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                rotation[i][j] = self.axes[i].dot(other.axes[j]);
                absolute[i][j] = rotation[i][j].abs() + 1.0e-6;
            }
        }
        let delta = other.center - self.center;
        let translation = [
            delta.dot(self.axes[0]),
            delta.dot(self.axes[1]),
            delta.dot(self.axes[2]),
        ];
        let a = [
            self.half_extents.x,
            self.half_extents.y,
            self.half_extents.z,
        ];
        let b = [
            other.half_extents.x,
            other.half_extents.y,
            other.half_extents.z,
        ];
        for i in 0..3 {
            let rb = b[0] * absolute[i][0] + b[1] * absolute[i][1] + b[2] * absolute[i][2];
            if translation[i].abs() > a[i] + rb {
                return false;
            }
        }
        for j in 0..3 {
            let projected = (0..3).map(|i| translation[i] * rotation[i][j]).sum::<f32>();
            let ra = a[0] * absolute[0][j] + a[1] * absolute[1][j] + a[2] * absolute[2][j];
            if projected.abs() > ra + b[j] {
                return false;
            }
        }
        for i in 0..3 {
            for j in 0..3 {
                let i1 = (i + 1) % 3;
                let i2 = (i + 2) % 3;
                let j1 = (j + 1) % 3;
                let j2 = (j + 2) % 3;
                let ra = a[i1] * absolute[i2][j] + a[i2] * absolute[i1][j];
                let rb = b[j1] * absolute[i][j2] + b[j2] * absolute[i][j1];
                let projected =
                    (translation[i2] * rotation[i1][j] - translation[i1] * rotation[i2][j]).abs();
                if projected > ra + rb {
                    return false;
                }
            }
        }
        true
    }

    /// Transforms center and basis axes by an affine transform.
    #[must_use]
    pub fn transformed(self, transform: Matrix3D) -> Self {
        let mut axes = [Vec3::ZERO; 3];
        let mut extents = [0.0; 3];
        for i in 0..3 {
            let transformed = transform.transform_vector(self.axes[i]);
            let scale = transformed.length();
            extents[i] = scale * self.half_extents[i];
            axes[i] = if scale > 0.0 {
                transformed / scale
            } else {
                self.axes[i]
            };
        }
        Self {
            center: transform.transform_point(self.center),
            half_extents: Vec3::from_array(extents),
            axes,
        }
    }
}

/// Compatibility spelling for `WWMath`'s oriented bounding box.
pub type OBBox = Obb;

