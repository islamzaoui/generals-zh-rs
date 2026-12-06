//! Obsolete mesh chunk fixtures (`w3d_obsolete.h`, `meshmdlio.cpp` dispatch).

use super::*;

#[test]
fn mesh_retains_preset_vertex_colors_and_per_tri_material_ids() {
    let mut header = vec![0; 116];
    header[40..44].copy_from_slice(&2_u32.to_le_bytes()); // triangles
    header[44..48].copy_from_slice(&3_u32.to_le_bytes()); // vertices
    header[48..52].copy_from_slice(&3_u32.to_le_bytes()); // materials (>1)
    let mut triangle = vec![0; 64];
    triangle[4..8].copy_from_slice(&1_u32.to_le_bytes());
    triangle[8..12].copy_from_slice(&2_u32.to_le_bytes());
    // Second triangle references stay in range (vertices 0,1,2 reused).
    triangle[36..40].copy_from_slice(&2_u32.to_le_bytes());

    // 0x0d: per-vertex RGBStruct records (RGB + pad).
    let colors = vec![255, 0, 0, 0, 0, 255, 0, 0, 0, 0, 255, 0];
    // 0x21: one uint16 material id per triangle.
    let mut per_tri = Vec::new();
    for id in [1_u16, 2] {
        per_tri.extend_from_slice(&id.to_le_bytes());
    }

    let root = container(
        0,
        vec![
            leaf(0x1f, header),
            leaf(0x002, vec![0; 36]),
            leaf(0x020, triangle),
            leaf(0x00d, colors),
            leaf(0x021, per_tri),
            // 0x0f DAMAGE and 0x15 MATERIALS3 are skipped like upstream and
            // remain available raw in `chunks`.
            leaf(0x00f, vec![1, 2, 3]),
            leaf(0x015, vec![4, 5]),
        ],
    );
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected")
    };
    assert_eq!(
        mesh.preset_vertex_colors,
        [[255, 0, 0], [0, 255, 0], [0, 0, 255]]
    );
    assert_eq!(mesh.per_triangle_material_ids, [1, 2]);
    assert_eq!(mesh.chunks.len(), 7);
}

#[test]
fn mesh_ignores_per_tri_materials_for_single_material_meshes() {
    // Upstream read_per_tri_materials returns without reading when the
    // header declares a single material, whatever the payload.
    let mut header = vec![0; 116];
    header[40..44].copy_from_slice(&1_u32.to_le_bytes());
    header[44..48].copy_from_slice(&3_u32.to_le_bytes());
    header[48..52].copy_from_slice(&1_u32.to_le_bytes());
    let root = container(
        0,
        vec![
            leaf(0x1f, header),
            leaf(0x002, vec![0; 36]),
            leaf(0x021, vec![9, 9, 9]), // wrong length, must be ignored
        ],
    );
    let W3dAsset::Mesh(mesh) = decode_asset(&root).unwrap() else {
        panic!("mesh expected")
    };
    assert_eq!(mesh.per_triangle_material_ids.len(), 0);
}

#[test]
fn decode_assets_isolates_a_broken_asset_as_other() {
    // Missing mesh header: strict decode fails, file-level decode retains
    // the chunk verbatim and still decodes the following box asset.
    let broken_mesh = container(0, vec![leaf(0x002, vec![0; 12])]);
    assert!(decode_asset(&broken_mesh).is_err());
    let mut box_data = vec![0; 68];
    box_data[8..12].copy_from_slice(b"Box1");
    let chunks = vec![broken_mesh, leaf(0x740, box_data)];
    let assets = decode_assets(&chunks).unwrap();
    assert!(matches!(&assets[0], W3dAsset::Other { chunk_type: 0, .. }));
    assert!(matches!(&assets[1], W3dAsset::Box(_)));
}

#[test]
fn mesh_rejects_preset_vertex_color_length_mismatch() {
    let mut header = vec![0; 116];
    header[44..48].copy_from_slice(&2_u32.to_le_bytes());
    let root = container(0, vec![leaf(0x1f, header), leaf(0x00d, vec![0; 4])]);
    assert!(matches!(
        decode_asset(&root),
        Err(W3dError::InvalidArraySize { child: 0x00d, .. })
    ));
}
