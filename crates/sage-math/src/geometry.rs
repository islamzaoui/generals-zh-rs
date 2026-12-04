//! Bounding volumes and intersection primitives used by SAGE world/collision code.
//!
//! Ported from: Core/Libraries/Source/WWVegas/WWMath/aabox.h, obbox.h,
//! plane.h, and sphere.h. Aabb keeps a min/max representation for Rust callers;
//! AABox uses the original center/half-extent representation.

use glam::Vec3;

use crate::{Matrix3D, sqrt_f32};

/// Axis-aligned bounding box in min/max form.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// Inclusive minimum corner.
    pub min: Vec3,
    /// Inclusive maximum corner.
    pub max: Vec3,
}

impl Aabb {
    /// Creates a box when all minimum components are no greater than their maxima.
    #[must_use]
    pub fn new(min: Vec3, max: Vec3) -> Option<Self> {
        (is_finite_vec3(min)
            && is_finite_vec3(max)
            && min.x <= max.x
            && min.y <= max.y
            && min.z <= max.z)
            .then_some(Self { min, max })
    }

    /// Computes the enclosing box for a point iterator; an empty iterator yields None.
    #[must_use]
    pub fn from_points(points: impl IntoIterator<Item = Vec3>) -> Option<Self> {
        let mut iter = points.into_iter();
        let first = iter.next()?;
        let (min, max) = iter.fold((first, first), |(lo, hi), point| {
            (lo.min(point), hi.max(point))
        });
        Self::new(min, max)
    }

    /// Returns the center.
    #[must_use]
    pub fn center(self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    /// Returns the half-size on each axis.
    #[must_use]
    pub fn half_extents(self) -> Vec3 {
        (self.max - self.min) * 0.5
    }

    /// Returns the volume.
    #[must_use]
    pub fn volume(self) -> f32 {
        let size = self.max - self.min;
        size.x * size.y * size.z
    }

    /// Tests whether a point is inside or on the box.
    #[must_use]
    pub fn contains(self, point: Vec3) -> bool {
        point.cmpge(self.min).all() && point.cmple(self.max).all()
    }

    /// Tests inclusive overlap with another box.
    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        self.min.cmple(other.max).all() && self.max.cmpge(other.min).all()
    }

    /// Extends this box to include a point.
    pub fn add_point(&mut self, point: Vec3) {
        self.min = self.min.min(point);
        self.max = self.max.max(point);
    }

    /// Extends this box to include another box.
    pub fn add_box(&mut self, other: Self) {
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
    }

    /// Projects the box onto an axis and returns the half-width of that projection.
    #[must_use]
    pub fn project_to_axis(self, axis: Vec3) -> f32 {
        self.half_extents().dot(axis.abs())
    }

    /// Transforms all eight corners and returns the enclosing axis-aligned box.
    #[must_use]
    pub fn transformed(self, transform: Matrix3D) -> Self {
        let mut result = Self {
            min: Vec3::splat(f32::INFINITY),
            max: Vec3::splat(f32::NEG_INFINITY),
        };
        for x in [self.min.x, self.max.x] {
            for y in [self.min.y, self.max.y] {
                for z in [self.min.z, self.max.z] {
                    result.add_point(transform.transform_point(Vec3::new(x, y, z)));
                }
            }
        }
        result
    }
}

/// Center/half-extent representation matching WWMath's AABoxClass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CenterExtentAabb {
    /// World-space center.
    pub center: Vec3,
    /// Non-negative half-extents.
    pub extent: Vec3,
}

impl CenterExtentAabb {
    /// Creates a center/half-extent box.
    #[must_use]
    pub fn new(center: Vec3, extent: Vec3) -> Option<Self> {
        (is_finite_vec3(center) && is_finite_vec3(extent) && extent.cmpge(Vec3::ZERO).all())
            .then_some(Self { center, extent })
    }

    /// Creates a box from inclusive minimum and maximum corners.
    #[must_use]
    pub fn from_min_max(min: Vec3, max: Vec3) -> Option<Self> {
        Aabb::new(min, max).map(|aabb| Self {
            center: aabb.center(),
            extent: aabb.half_extents(),
        })
    }

    /// Returns the inclusive minimum corner.
    #[must_use]
    pub fn min(self) -> Vec3 {
        self.center - self.extent
    }

    /// Returns the inclusive maximum corner.
    #[must_use]
    pub fn max(self) -> Vec3 {
        self.center + self.extent
    }

    /// Converts to min/max storage.
    #[must_use]
    pub fn to_aabb(self) -> Aabb {
        Aabb {
            min: self.min(),
            max: self.max(),
        }
    }

    /// Returns the volume.
    #[must_use]
    pub fn volume(self) -> f32 {
        8.0 * self.extent.x * self.extent.y * self.extent.z
    }

    /// Tests inclusive point containment.
    #[must_use]
    pub fn contains(self, point: Vec3) -> bool {
        self.to_aabb().contains(point)
    }

    /// Tests inclusive box overlap.
    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        self.to_aabb().intersects(other.to_aabb())
    }

    /// Returns the projection radius along an arbitrary axis.
    #[must_use]
    pub fn project_to_axis(self, axis: Vec3) -> f32 {
        self.extent.dot(axis.abs())
    }

    /// Adds a point while preserving center/extent storage.
    pub fn add_point(&mut self, point: Vec3) {
        let bounds = self.to_aabb();
        let expanded = Aabb {
            min: bounds.min.min(point),
            max: bounds.max.max(point),
        };
        self.center = expanded.center();
        self.extent = expanded.half_extents();
    }

    /// Adds another center/extent box.
    pub fn add_box(&mut self, other: Self) {
        let mut bounds = self.to_aabb();
        bounds.add_box(other.to_aabb());
        self.center = bounds.center();
        self.extent = bounds.half_extents();
    }

    /// Transforms the box and encloses its resulting oriented shape.
    #[must_use]
    pub fn transformed(self, transform: Matrix3D) -> Self {
        let bounds = self.to_aabb().transformed(transform);
        Self {
            center: bounds.center(),
            extent: bounds.half_extents(),
        }
    }
}

/// Compatibility spelling for the original center/half-extent AABoxClass.
pub type AABox = CenterExtentAabb;

/// Axis-aligned box represented by minimum and maximum corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MinMaxAabb {
    /// Inclusive minimum corner.
    pub min: Vec3,
    /// Inclusive maximum corner.
    pub max: Vec3,
}

impl MinMaxAabb {
    /// Creates an ordered min/max box.
    #[must_use]
    pub fn new(min: Vec3, max: Vec3) -> Option<Self> {
        Aabb::new(min, max).map(|_| Self { min, max })
    }
    /// Converts to center/half-extent storage.
    #[must_use]
    pub fn to_center_extent(self) -> CenterExtentAabb {
        CenterExtentAabb {
            center: (self.min + self.max) * 0.5,
            extent: (self.max - self.min) * 0.5,
        }
    }
    /// Extends this box to include a point.
    pub fn add_point(&mut self, point: Vec3) {
        self.min = self.min.min(point);
        self.max = self.max.max(point);
    }
    /// Extends this box to include another min/max box.
    pub fn add_box(&mut self, other: Self) {
        self.min = self.min.min(other.min);
        self.max = self.max.max(other.max);
    }
}

/// A sphere represented by its center and radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sphere {
    /// Sphere center.
    pub center: Vec3,
    /// Non-negative radius.
    pub radius: f32,
}

impl Sphere {
    /// Creates a sphere if its center and radius are finite and the radius is non-negative.
    #[must_use]
    pub fn new(center: Vec3, radius: f32) -> Option<Self> {
        (is_finite_vec3(center) && radius.is_finite() && radius >= 0.0)
            .then_some(Self { center, radius })
    }

    /// Builds the original fast approximate enclosing sphere for a point collection.
    ///
    /// This follows the six-extrema/two-pass Graphics Gems procedure in SphereClass.
    #[must_use]
    pub fn from_points(points: &[Vec3]) -> Option<Self> {
        let first = *points.first()?;
        if points.iter().any(|point| !is_finite_vec3(*point)) {
            return None;
        }
        let mut extrema = [first; 6]; // xmin, xmax, ymin, ymax, zmin, zmax
        for &point in &points[1..] {
            if point.x < extrema[0].x {
                extrema[0] = point;
            }
            if point.x > extrema[1].x {
                extrema[1] = point;
            }
            if point.y < extrema[2].y {
                extrema[2] = point;
            }
            if point.y > extrema[3].y {
                extrema[3] = point;
            }
            if point.z < extrema[4].z {
                extrema[4] = point;
            }
            if point.z > extrema[5].z {
                extrema[5] = point;
            }
        }
        let pairs = [
            (extrema[0], extrema[1]),
            (extrema[2], extrema[3]),
            (extrema[4], extrema[5]),
        ];
        let mut pair = pairs[0];
        let mut max_span = (pair.1 - pair.0).length_squared();
        for candidate in pairs.into_iter().skip(1) {
            let span = (candidate.1 - candidate.0).length_squared();
            if span > max_span {
                max_span = span;
                pair = candidate;
            }
        }
        let mut center = (pair.0 + pair.1) * 0.5;
        let mut radius_squared = (pair.1 - center).length_squared();
        let mut radius = sqrt_f32(radius_squared);
        for &point in points {
            let delta = point - center;
            let distance_squared = delta.length_squared();
            if distance_squared > radius_squared {
                let distance = sqrt_f32(distance_squared);
                radius = (radius + distance) * 0.5;
                radius_squared = radius * radius;
                let old_to_new = distance - radius;
                center = (center * radius + point * old_to_new) / distance;
            }
        }
        Self::new(center, radius)
    }

    /// Tests sphere overlap using squared distances.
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

    /// Re-centers the sphere while preserving enclosure.
    pub fn recenter(&mut self, new_center: Vec3) {
        self.radius += (self.center - new_center).length();
        self.center = new_center;
    }

    /// Expands this sphere to include another sphere.
    pub fn add_sphere(&mut self, other: Self) {
        let delta = other.center - self.center;
        let distance = delta.length();
        if self.radius >= distance + other.radius {
            return;
        }
        if other.radius >= distance + self.radius {
            *self = other;
            return;
        }
        if distance == 0.0 {
            self.radius = self.radius.max(other.radius);
            return;
        }
        let new_radius = (distance + self.radius + other.radius) * 0.5;
        self.center += delta * ((new_radius - self.radius) / distance);
        self.radius = new_radius;
    }

    /// Returns sphere volume.
    #[must_use]
    pub fn volume(self) -> f32 {
        (4.0 / 3.0) * crate::WWMATH_PI * self.radius * self.radius * self.radius
    }

    /// True when center and radius are valid.
    #[must_use]
    pub fn is_valid(self) -> bool {
        is_finite_vec3(self.center) && self.radius.is_finite() && self.radius >= 0.0
    }

    /// Transforms the center and conservatively scales radius by the largest basis length.
    #[must_use]
    pub fn transformed(self, transform: Matrix3D) -> Self {
        let linear = transform.linear();
        let sx = Vec3::new(
            linear.get(0, 0).unwrap(),
            linear.get(1, 0).unwrap(),
            linear.get(2, 0).unwrap(),
        )
        .length();
        let sy = Vec3::new(
            linear.get(0, 1).unwrap(),
            linear.get(1, 1).unwrap(),
            linear.get(2, 1).unwrap(),
        )
        .length();
        let sz = Vec3::new(
            linear.get(0, 2).unwrap(),
            linear.get(1, 2).unwrap(),
            linear.get(2, 2).unwrap(),
        )
        .length();
        Self {
            center: transform.transform_point(self.center),
            radius: self.radius * sx.max(sy).max(sz),
        }
    }
}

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

/// Compatibility spelling for WWMath's oriented bounding box.
pub type OBBox = Obb;

fn is_finite_vec3(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Matrix3D, Matrix3x3};

    #[test]
    fn aabb_inclusive_containment_overlap_and_transform_work() {
        let bounds = Aabb::new(Vec3::ZERO, Vec3::ONE).unwrap();
        let touching = Aabb::new(Vec3::ONE, Vec3::splat(2.0)).unwrap();
        let separated = Aabb::new(Vec3::splat(2.0), Vec3::splat(3.0)).unwrap();
        assert!(bounds.contains(Vec3::ONE));
        assert!(bounds.intersects(touching));
        assert!(!bounds.intersects(separated));
        assert_eq!(bounds.volume(), 1.0);
        let transform = Matrix3D::from_rotation_translation(
            Matrix3x3::rotation_z(std::f32::consts::FRAC_PI_2),
            Vec3::new(3.0, 0.0, 0.0),
        );
        let transformed = Aabb::new(Vec3::ZERO, Vec3::ONE)
            .unwrap()
            .transformed(transform);
        assert!((transformed.min.x - 2.0).abs() < 1.0e-6);
        assert!((transformed.max.y - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn center_extent_box_addition_and_projection_match_wwmath() {
        let mut bounds = CenterExtentAabb::new(Vec3::ZERO, Vec3::ONE).unwrap();
        bounds.add_point(Vec3::new(3.0, 0.0, 0.0));
        assert_eq!(bounds.max(), Vec3::new(3.0, 1.0, 1.0));
        assert_eq!(bounds.project_to_axis(Vec3::X), 1.5);
        assert_eq!(bounds.volume(), 12.0);
    }

    #[test]
    fn sphere_construction_union_transform_and_intersections_work() {
        let sphere =
            Sphere::from_points(&[Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::Y])
                .unwrap();
        assert!(sphere.radius >= 1.0);
        let mut enclosing = Sphere::new(Vec3::ZERO, 1.0).unwrap();
        enclosing.add_sphere(Sphere::new(Vec3::new(3.0, 0.0, 0.0), 1.0).unwrap());
        assert!((enclosing.radius - 2.0).abs() < 1.0e-6);
        assert!(enclosing.intersects(Sphere::new(Vec3::new(4.0, 0.0, 0.0), 1.0).unwrap()));
        let scale = Matrix3D::from_rows([
            [2.0, 0.0, 0.0, 0.0],
            [0.0, 3.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ]);
        assert!(
            (Sphere::new(Vec3::ZERO, 1.0)
                .unwrap()
                .transformed(scale)
                .radius
                - 3.0)
                .abs()
                < 1.0e-6
        );
    }

    #[test]
    fn plane_classifies_segments_and_intersects_other_planes() {
        let plane = Plane::from_point_normal(Vec3::ZERO, Vec3::Z).unwrap();
        assert!(plane.in_front(Vec3::Z));
        assert_eq!(plane.classify_point(Vec3::ZERO, 1.0e-6), PlaneSide::On);
        let (side, t) = plane.classify_segment(Vec3::Z, -Vec3::Z, 1.0e-6);
        assert_eq!(side, PlaneSide::Intersect);
        assert_eq!(t, Some(0.5));
        let other = Plane::from_point_normal(Vec3::ZERO, Vec3::Y).unwrap();
        let (direction, point) = plane.intersect_planes(other).unwrap();
        assert!((direction.dot(Vec3::X).abs() - 1.0).abs() < 1.0e-6);
        assert!(point.length() < 1.0e-6);
    }

    #[test]
    fn oriented_boxes_use_all_sat_axes() {
        let a = Obb::axis_aligned(Aabb::new(Vec3::splat(-1.0), Vec3::ONE).unwrap());
        let b = Obb::axis_aligned(Aabb::new(Vec3::new(1.0, -0.5, -0.5), Vec3::splat(2.0)).unwrap());
        assert!(a.intersects(b));
        let far = Obb::axis_aligned(Aabb::new(Vec3::splat(4.0), Vec3::splat(5.0)).unwrap());
        assert!(!a.intersects(far));
    }
}
