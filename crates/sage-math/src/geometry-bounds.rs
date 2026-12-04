//! Axis-aligned bounds and sphere primitives used by SAGE geometry.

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

/// Center/half-extent representation matching `WWMath`'s `AABoxClass`.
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

/// Compatibility spelling for the original center/half-extent `AABoxClass`.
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
    /// This follows the six-extrema/two-pass Graphics Gems procedure in `SphereClass`.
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
                radius = f32::midpoint(radius, distance);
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

pub(super) fn is_finite_vec3(value: Vec3) -> bool {
    value.x.is_finite() && value.y.is_finite() && value.z.is_finite()
}
