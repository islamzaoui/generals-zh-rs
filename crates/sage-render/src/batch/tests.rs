use super::*;

#[test]
fn road_and_bridge_generate_distinct_deck_heights() {
    let route = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [8.0, 1.0, 0.0]];
    let road = RoadMesh::from_polyline(&route, 2.0, [1.0; 4]).unwrap();
    let bridge = BridgeMesh::from_polyline(&route, 2.0, 3.0, [1.0; 4]).unwrap();
    assert_eq!(road.indices.len(), 12);
    assert_eq!(bridge.vertices[0].position[1], 3.0);
}

#[test]
fn water_wave_updates_height_and_normal_deterministically() {
    let mut water = WaterMesh::grid(8.0, 8.0, 3, 3, 2.0, [0.1, 0.2, 0.4, 0.7]).unwrap();
    water.update_waves(1.0, 0.5, 4.0);
    assert_ne!(water.vertices[4].position[1], 2.0);
    assert!((glam::Vec3::from_array(water.vertices[4].normal).length() - 1.0).abs() < 0.001);
}

#[test]
fn shadow_projection_hits_receiver_plane() {
    let shadow = ShadowMesh::project_to_plane(
        &[[0.0, 4.0, 0.0], [1.0, 4.0, 0.0], [0.0, 4.0, 1.0]],
        &[0, 1, 2],
        [0.5, -1.0, 0.25],
        0.0,
        0.4,
    )
    .unwrap();
    assert!(
        shadow
            .vertices
            .iter()
            .all(|vertex| (vertex.position[1] - 0.001).abs() < 0.0001)
    );
}

#[test]
fn sprite_batch_emits_six_indices_per_quad() {
    let mut batch = SpriteBatch::default();
    batch
        .push(SpriteQuad {
            position: [4.0, 8.0],
            size: [100.0, 24.0],
            uv_min: [0.0, 0.0],
            uv_max: [1.0, 1.0],
            color: [1.0; 4],
        })
        .unwrap();
    assert_eq!(batch.quad_count(), 1);
    assert_eq!(batch.vertices.len(), 4);
    assert_eq!(batch.indices.len(), 6);
}

#[test]
fn sprite_batch_accepts_rotated_atlas_uvs() {
    let mut batch = SpriteBatch::default();
    batch
        .push_with_uvs(
            SpriteQuad {
                position: [0.0, 0.0],
                size: [10.0, 20.0],
                uv_min: [0.0, 0.0],
                uv_max: [1.0, 1.0],
                color: [1.0; 4],
            },
            [[1.0, 0.0], [1.0, 0.5], [0.0, 0.0], [0.0, 0.5]],
        )
        .expect("rotated sprite");

    assert_eq!(batch.vertices[0].uv, [1.0, 0.0]);
    assert_eq!(batch.vertices[1].uv, [1.0, 0.5]);
    assert_eq!(batch.vertices[2].uv, [0.0, 0.0]);
    assert_eq!(batch.vertices[3].uv, [0.0, 0.5]);
    assert_eq!(batch.indices, [0, 2, 1, 1, 2, 3]);
}

#[test]
fn sprite_batch_rejects_non_finite_corner_uvs() {
    let mut batch = SpriteBatch::default();
    let quad = SpriteQuad {
        position: [0.0, 0.0],
        size: [10.0, 10.0],
        uv_min: [0.0, 0.0],
        uv_max: [1.0, 1.0],
        color: [1.0; 4],
    };
    assert!(
        batch
            .push_with_uvs(quad, [[0.0, 0.0], [f32::NAN, 0.0], [0.0, 1.0], [1.0, 1.0]])
            .is_err()
    );
}
