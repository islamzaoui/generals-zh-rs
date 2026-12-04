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
