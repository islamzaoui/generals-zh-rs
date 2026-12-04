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
        assert_eq!(bounds.project_to_axis(Vec3::X), 2.0);
        assert_eq!(bounds.volume(), 12.0);
    }

    #[test]
    fn sphere_construction_union_transform_and_intersections_work() {
        let sphere =
            Sphere::from_points(&[Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::Y])
                .unwrap();
        assert!(sphere.radius >= 1.0);
        let mut enclosing = Sphere::new(Vec3::ZERO, 1.0).unwrap();
        enclosing.add_sphere(Sphere::new(Vec3::new(2.0, 0.0, 0.0), 1.0).unwrap());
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
