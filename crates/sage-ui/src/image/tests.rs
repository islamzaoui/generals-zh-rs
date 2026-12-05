//! Regression tests for mapped-image registration and atlas geometry.

use super::*;

fn image(name: &str) -> MappedImage {
    MappedImage::new(
        name,
        "Data/UI/Textures.tga",
        [100, 80],
        ImageRect {
            left: 10,
            top: 20,
            right: 30,
            bottom: 40,
        },
        MappedImageStatus::default(),
    )
    .expect("image definition")
}

#[test]
fn source_rectangle_resolves_uvs_and_logical_size() {
    let image = image("Button");
    assert_eq!(image.image_size, [20, 20]);
    assert_eq!(image.uv_min, [0.1, 0.25]);
    assert_eq!(image.uv_max, [0.3, 0.5]);
    let command = image.draw_command(12.0, 24.0, [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(command.position, [12.0, 24.0]);
    assert_eq!(command.size, [20.0, 20.0]);
    assert!(!command.rotated_clockwise);
}

#[test]
fn clockwise_packed_images_swap_logical_dimensions() {
    let status = MappedImageStatus::ROTATED_90_CLOCKWISE;
    let image = MappedImage::new(
        "Rotated",
        "atlas.tga",
        [128, 64],
        ImageRect { left: 8, top: 4, right: 28, bottom: 14 },
        status,
    )
    .expect("rotated image");

    assert_eq!(image.image_size, [10, 20]);
    let command = image.draw_command(0.0, 0.0, [1.0; 4]);
    assert!(command.rotated_clockwise);
    assert_eq!(
        command.uv_corners,
        [
            [28.0 / 128.0, 4.0 / 64.0],
            [28.0 / 128.0, 14.0 / 64.0],
            [8.0 / 128.0, 4.0 / 64.0],
            [8.0 / 128.0, 14.0 / 64.0],
        ]
    );
}

#[test]
fn image_status_names_match_the_upstream_bit_flags() {
    let status = MappedImageStatus::from_names(&[
        "ROTATED_90_CLOCKWISE".to_owned(),
        "RAW_TEXTURE".to_owned(),
    ]);
    assert!(status.contains(MappedImageStatus::ROTATED_90_CLOCKWISE));
    assert!(status.contains(MappedImageStatus::RAW_TEXTURE));
}

#[test]
fn invalid_atlas_dimensions_and_source_rectangles_are_rejected() {
    assert_eq!(
        MappedImage::new(
            "bad",
            "texture",
            [0, 10],
            ImageRect { left: 0, top: 0, right: 1, bottom: 1 },
            MappedImageStatus::default()
        ),
        Err(MappedImageError::InvalidTextureSize)
    );
    assert_eq!(
        MappedImage::new(
            "bad",
            "texture",
            [10, 10],
            ImageRect { left: 0, top: 0, right: 11, bottom: 1 },
            MappedImageStatus::default()
        ),
        Err(MappedImageError::InvalidSourceRect)
    );
    assert_eq!(
        MappedImage::new(
            "bad",
            "texture",
            [10, 10],
            ImageRect { left: 4, top: 0, right: 4, bottom: 1 },
            MappedImageStatus::default()
        ),
        Err(MappedImageError::InvalidSourceRect)
    );
}

#[test]
fn collection_lookup_is_case_insensitive_and_does_not_allow_overrides() {
    let mut collection = MappedImageCollection::default();
    collection.insert(image("Button")).expect("insert");
    assert!(collection.get("button").is_some());
    assert!(collection.get("BUTTON").is_some());
    assert_eq!(collection.len(), 1);
    assert_eq!(
        collection.insert(image("button")),
        Err(MappedImageError::DuplicateName("button".to_owned()))
    );
    collection.clear();
    assert!(collection.is_empty());
}
