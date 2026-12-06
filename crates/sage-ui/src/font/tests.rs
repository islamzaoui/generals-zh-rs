//! Regression tests for font atlas construction and `DisplayString` behavior.

use super::*;

fn glyph(character: char, width: u32, height: u32, advance: f32) -> GlyphBitmap {
    let pixels = usize::try_from(width * height).expect("small fixture");
    GlyphBitmap {
        character,
        width,
        height,
        coverage: vec![255; pixels],
        advance,
        bearing_x: 0.0,
        bearing_y: 7.0,
    }
}

fn key() -> FontKey {
    FontKey::new("Arial", 12, false).expect("font key")
}

fn atlas() -> GlyphAtlas {
    let glyphs = [
        glyph('A', 2, 3, 4.0),
        glyph('B', 2, 3, 4.0),
        glyph('?', 2, 3, 4.0),
        glyph(' ', 0, 0, 2.0),
    ];
    GlyphAtlasBuilder::new(32, 16, 1)
        .build(
            key(),
            FontMetrics {
                ascent: 7.0,
                descent: 2.0,
                line_gap: 1.0,
            },
            &glyphs,
        )
        .expect("glyph atlas")
}

#[test]
fn atlas_builder_packs_coverage_and_normalized_uvs() {
    let atlas = atlas();
    assert_eq!((atlas.width(), atlas.height()), (32, 16));
    assert_eq!(atlas.glyph_count(), 4);
    assert_eq!(atlas.pixels()[33], 255);
    let (_, glyph) = atlas.glyph('A').expect("A glyph");
    assert_eq!((glyph.width, glyph.height), (2, 3));
    assert_eq!(glyph.atlas_position, [1, 1]);
    assert_eq!(glyph.uv_min, [1.0 / 32.0, 1.0 / 16.0]);
    assert_eq!(glyph.uv_max, [3.0 / 32.0, 4.0 / 16.0]);
}

#[test]
fn atlas_falls_back_to_replacement_character_then_question_mark() {
    let atlas = atlas();
    let (character, metric) = atlas.glyph('Z').expect("fallback glyph");
    assert_eq!(character, '?');
    assert_eq!(metric.advance, 4.0);
}

#[test]
fn atlas_rejects_duplicate_glyphs_malformed_pixels_and_overflow() {
    let duplicate = [glyph('A', 1, 1, 1.0), glyph('A', 1, 1, 1.0)];
    assert_eq!(
        GlyphAtlasBuilder::new(8, 8, 1).build(
            key(),
            FontMetrics {
                ascent: 6.0,
                descent: 2.0,
                line_gap: 0.0
            },
            &duplicate,
        ),
        Err(FontError::DuplicateGlyph('A'))
    );

    let mut malformed = glyph('A', 2, 2, 3.0);
    malformed.coverage.pop();
    assert!(matches!(
        GlyphAtlasBuilder::new(8, 8, 1).build(
            key(),
            FontMetrics {
                ascent: 6.0,
                descent: 2.0,
                line_gap: 0.0
            },
            &[malformed],
        ),
        Err(FontError::InvalidGlyphPixels { character: 'A', .. })
    ));

    let too_large = glyph('A', 8, 8, 8.0);
    assert_eq!(
        GlyphAtlasBuilder::new(8, 8, 1).build(
            key(),
            FontMetrics {
                ascent: 6.0,
                descent: 2.0,
                line_gap: 0.0
            },
            &[too_large],
        ),
        Err(FontError::AtlasFull)
    );
}

#[test]
fn text_layout_measures_newlines_and_centers_each_line() {
    let atlas = atlas();
    let layout = atlas
        .layout_text(
            "A A\nAA",
            TextLayoutOptions {
                max_width: Some(12.0),
                center_lines: true,
                hard_wrap: false,
            },
        )
        .expect("layout");

    assert_eq!(layout.lines.len(), 2);
    assert_eq!(layout.lines[0].width, 10.0);
    assert_eq!(layout.lines[0].offset_x, 1.0);
    assert_eq!(layout.lines[1].width, 8.0);
    assert_eq!(layout.lines[1].offset_x, 2.0);
    assert_eq!(layout.height, 20.0);
    assert_eq!(layout.glyphs[0].position, [1.0, 0.0]);
    assert_eq!(layout.glyphs[4].position[1], 10.0);
}

#[test]
fn text_layout_wraps_words_and_optionally_splits_long_tokens() {
    let atlas = atlas();
    let words = atlas
        .layout_text(
            "A A A",
            TextLayoutOptions {
                max_width: Some(10.0),
                center_lines: false,
                hard_wrap: false,
            },
        )
        .expect("word wrap");
    assert_eq!(words.lines.len(), 2);
    assert_eq!(words.lines[0].width, 10.0);
    assert_eq!(words.lines[1].width, 4.0);

    let hard = atlas
        .layout_text(
            "AAA",
            TextLayoutOptions {
                max_width: Some(8.0),
                center_lines: false,
                hard_wrap: true,
            },
        )
        .expect("hard wrap");
    assert_eq!(hard.lines.len(), 2);
    assert_eq!(hard.lines[0].width, 8.0);
    assert_eq!(hard.lines[1].width, 4.0);
}

#[test]
fn empty_text_has_zero_extents_and_prefix_width_ignores_newlines() {
    let atlas = atlas();
    let empty = atlas
        .layout_text("", TextLayoutOptions::default())
        .expect("empty");
    assert_eq!(empty.width, 0.0);
    assert_eq!(empty.height, 0.0);
    assert_eq!(empty.lines.len(), 0);
    assert_eq!(atlas.measure_prefix("A\nA", Some(3)), 8.0);
}

#[test]
fn display_string_tracks_content_changes_and_reset_releases_font_assignment() {
    let mut display = DisplayString::new(key());
    assert_eq!(display.revision(), 0);
    display.set_text("hello");
    assert_eq!(display.revision(), 1);
    display.set_text("hello");
    assert_eq!(display.revision(), 1);
    display.append_char('!');
    assert_eq!(display.text(), "hello!");
    assert_eq!(display.revision(), 2);
    display.truncate_by(2);
    assert_eq!(display.text(), "hell");
    display.truncate_to(2);
    assert_eq!(display.text(), "he");

    display.set_word_wrap(Some(24.0)).expect("wrap width");
    display.set_word_wrap_centered(true);
    display.set_use_hotkey(true);
    display.reset();
    assert_eq!(display.text(), "");
    assert!(display.font().is_none());
    assert!(!display.uses_hotkey());
    assert!(matches!(
        display.layout(&FontLibrary::default()),
        Err(FontError::MissingDisplayStringFont)
    ));
}

#[test]
fn font_library_registers_unique_face_size_weight_variants() {
    let mut fonts = FontLibrary::default();
    fonts.register(atlas()).expect("register");
    assert_eq!(fonts.len(), 1);
    assert!(fonts.get(&key()).is_some());
    assert_eq!(
        fonts.register(atlas()),
        Err(FontError::DuplicateFont(key()))
    );
    fonts.reset();
    assert!(fonts.is_empty());
}

#[test]
fn key_and_global_language_scaling_follow_upstream_clamps() {
    assert_eq!(
        FontKey::new("Arial", 1024, true)
            .expect("clamped")
            .point_size,
        512
    );
    assert_eq!(
        FontKey::new("Arial", 0, false),
        Err(FontError::InvalidPointSize(0))
    );
    assert_eq!(FontKey::new("  ", 12, false), Err(FontError::EmptyFace));

    let mut config = FontConfiguration {
        resolution_adjustment: 1.0,
        resolution_method: ResolutionFontSizeMethod::Classic,
        ..FontConfiguration::default()
    };
    assert_eq!(config.adjusted_point_size(12, 3200, 1200, None), Ok(24));
    config.resolution_method = ResolutionFontSizeMethod::ClassicNoCeiling;
    assert_eq!(config.adjusted_point_size(12, 2400, 1200, None), Ok(36));
    config.resolution_method = ResolutionFontSizeMethod::Strict;
    assert_eq!(config.adjusted_point_size(12, 1600, 600, None), Ok(12));
    config.resolution_method = ResolutionFontSizeMethod::Balanced;
    assert_eq!(config.adjusted_point_size(12, 1600, 600, None), Ok(14));
    assert_eq!(config.adjusted_point_size(12, 400, 300, None), Ok(12));
}

#[test]
fn atlas_coverage_expands_to_white_rgba_texture_pixels() {
    let mut coverage = glyph('A', 2, 1, 3.0);
    coverage.coverage = vec![0, 127];
    let atlas = GlyphAtlasBuilder::new(4, 4, 1)
        .build(
            key(),
            FontMetrics {
                ascent: 6.0,
                descent: 2.0,
                line_gap: 0.0,
            },
            &[coverage],
        )
        .expect("atlas");
    let rgba = atlas.rgba8_pixels();
    assert_eq!(rgba.len(), 4 * 4 * 4);
    let pixel = (4 + 1) * 4;
    assert_eq!(&rgba[pixel..pixel + 4], &[255, 255, 255, 0]);
    assert_eq!(&rgba[pixel + 4..pixel + 8], &[255, 255, 255, 127]);
}

struct FixtureRasterizer;

impl GlyphRasterizer for FixtureRasterizer {
    fn rasterize(&mut self, font: &FontKey, characters: &[char]) -> Result<RasterizedFont, String> {
        if font.face != "arial" {
            return Err("unexpected font face".to_owned());
        }
        Ok(RasterizedFont {
            metrics: FontMetrics {
                ascent: 7.0,
                descent: 2.0,
                line_gap: 1.0,
            },
            glyphs: characters
                .iter()
                .copied()
                .map(|character| glyph(character, 1, 1, 2.0))
                .collect(),
        })
    }
}

#[test]
fn font_library_loads_a_backend_rasterized_font_variant() {
    let mut fonts = FontLibrary::default();
    let loaded = fonts
        .load(key(), &['A', 'B', '?'], &mut FixtureRasterizer, 16, 16, 1)
        .expect("load font");
    assert_eq!(loaded.glyph_count(), 3);
    assert_eq!(fonts.len(), 1);
}
