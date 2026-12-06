use super::*;

#[test]
fn wnd_labels_are_batched_from_registered_glyph_atlases() {
    let key = FontKey::new("Arial", 12, false).expect("font key");
    let atlas = GlyphAtlasBuilder::new(16, 16, 1)
        .build(
            key.clone(),
            FontMetrics {
                ascent: 3.0,
                descent: 1.0,
                line_gap: 0.0,
            },
            &[GlyphBitmap {
                character: '?',
                width: 2,
                height: 2,
                coverage: vec![255; 4],
                advance: 3.0,
                bearing_x: 0.0,
                bearing_y: 2.0,
            }],
        )
        .expect("glyph atlas");
    let mut fonts = FontLibrary::default();
    fonts.register(atlas).expect("register atlas");
    let configuration = FontConfiguration {
        default_window_font: key,
        ..FontConfiguration::default()
    };

    let mut panel = window("Panel", WindowType::User, "", "", "");
    panel.text_label = "Panel".to_owned();
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    ui.load_layout(&layout(vec![panel]), &mut recorder);

    let batches = ui
        .build_sprite_batches_with_fonts(
            &MappedImageCollection::default(),
            &fonts,
            &configuration,
            [800, 600],
        )
        .expect("build text batches");
    assert_eq!(batches.len(), 1);
    assert!(
        batches[0]
            .texture
            .as_deref()
            .is_some_and(|texture| texture.starts_with("__ui_fonts/"))
    );
    assert_eq!(batches[0].batch.quad_count(), 5);
}
