//! Deterministic CPU-side rasterized glyph atlas packing.

// Pixel and metric extents are small integers, well inside f32's exact integer range.
#![allow(clippy::cast_precision_loss)]

use std::collections::BTreeMap;

use super::{FontError, FontKey};

/// Font-wide vertical metrics, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    /// Distance from the baseline to the top of capital glyphs.
    pub ascent: f32,
    /// Distance from the baseline to the bottom of descenders.
    pub descent: f32,
    /// Extra vertical space between lines.
    pub line_gap: f32,
}

impl FontMetrics {
    /// Returns the line advance used by `DisplayString` layout.
    #[must_use]
    pub fn line_height(self) -> f32 {
        self.ascent + self.descent + self.line_gap
    }

    fn validate(self) -> bool {
        self.ascent.is_finite()
            && self.descent.is_finite()
            && self.line_gap.is_finite()
            && self.ascent >= 0.0
            && self.descent >= 0.0
            && self.line_gap >= 0.0
            && self.line_height() > 0.0
    }
}

/// Rasterized grayscale coverage for one Unicode scalar.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphBitmap {
    /// Character represented by this raster.
    pub character: char,
    /// Bitmap width in pixels.
    pub width: u32,
    /// Bitmap height in pixels.
    pub height: u32,
    /// One 8-bit coverage value per pixel, row-major.
    pub coverage: Vec<u8>,
    /// Horizontal advance to the next glyph.
    pub advance: f32,
    /// Horizontal offset from the pen to the bitmap's left edge.
    pub bearing_x: f32,
    /// Baseline-to-top offset for the bitmap.
    pub bearing_y: f32,
}

/// Packed glyph data and normalized atlas coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlyphMetric {
    /// Bitmap width in pixels.
    pub width: u32,
    /// Bitmap height in pixels.
    pub height: u32,
    /// Horizontal advance to the next glyph.
    pub advance: f32,
    /// Horizontal offset from the pen to the bitmap's left edge.
    pub bearing_x: f32,
    /// Baseline-to-top offset for the bitmap.
    pub bearing_y: f32,
    /// Top-left normalized atlas coordinate.
    pub uv_min: [f32; 2],
    /// Bottom-right normalized atlas coordinate.
    pub uv_max: [f32; 2],
    /// Top-left pixel in the atlas.
    pub atlas_position: [u32; 2],
}

/// A grayscale coverage atlas for one resolved font variant.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphAtlas {
    key: FontKey,
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    metrics: FontMetrics,
    glyphs: BTreeMap<char, GlyphMetric>,
}

impl GlyphAtlas {
    /// Returns the font key represented by this atlas.
    #[must_use]
    pub const fn key(&self) -> &FontKey {
        &self.key
    }

    /// Returns atlas width in pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Returns atlas height in pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Returns the packed grayscale coverage buffer.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Returns the font-wide line metrics.
    #[must_use]
    pub const fn font_metrics(&self) -> FontMetrics {
        self.metrics
    }

    /// Returns metrics for one character, falling back to U+FFFD and then '?'.
    #[must_use]
    pub fn glyph(&self, character: char) -> Option<(char, GlyphMetric)> {
        self.glyphs
            .get(&character)
            .copied()
            .map(|metric| (character, metric))
            .or_else(|| {
                self.glyphs
                    .get(&char::REPLACEMENT_CHARACTER)
                    .copied()
                    .map(|metric| (char::REPLACEMENT_CHARACTER, metric))
            })
            .or_else(|| self.glyphs.get(&'?').copied().map(|metric| ('?', metric)))
    }

    /// Expands grayscale coverage into white RGBA pixels with coverage in alpha.
    ///
    /// The resulting buffer can be passed to sage-render's `TextureImage::rgba8`.
    #[must_use]
    pub fn rgba8_pixels(&self) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(self.pixels.len().saturating_mul(4));
        for alpha in &self.pixels {
            rgba.extend_from_slice(&[255, 255, 255, *alpha]);
        }
        rgba
    }

    /// Returns the number of glyphs packed into the atlas.
    #[must_use]
    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }
}

/// Deterministic shelf packer for a set of rasterized glyphs.
#[derive(Debug, Clone, Copy)]
pub struct GlyphAtlasBuilder {
    width: u32,
    height: u32,
    padding: u32,
}

impl GlyphAtlasBuilder {
    /// Creates an atlas builder with fixed dimensions and inter-glyph padding.
    #[must_use]
    pub const fn new(width: u32, height: u32, padding: u32) -> Self {
        Self {
            width,
            height,
            padding,
        }
    }

    /// Packs glyphs in input order and copies their coverage into a zero-filled atlas.
    ///
    /// Duplicate characters, malformed coverage buffers, invalid metrics, and
    /// atlas overflow are rejected rather than creating partially usable fonts.
    ///
    /// # Errors
    ///
    /// Returns [`FontError::InvalidAtlasSize`] for a zero or oversized (above 8192 pixels)
    /// dimension or invalid metrics, [`FontError::DuplicateGlyph`] for a repeated
    /// character, [`FontError::InvalidGlyphPixels`] when coverage does not match the
    /// glyph size, [`FontError::InvalidGlyphMetrics`] for non-finite advances, and
    /// [`FontError::AtlasFull`] when the glyphs do not fit.
    pub fn build(
        self,
        key: FontKey,
        metrics: FontMetrics,
        glyphs: &[GlyphBitmap],
    ) -> Result<GlyphAtlas, FontError> {
        if self.width == 0
            || self.height == 0
            || self.width > 8192
            || self.height > 8192
            || !metrics.validate()
        {
            return Err(FontError::InvalidAtlasSize);
        }
        let pixel_count = usize::try_from(self.width)
            .ok()
            .and_then(|width| {
                usize::try_from(self.height)
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .ok_or(FontError::InvalidAtlasSize)?;
        let mut pixels = vec![0; pixel_count];
        let mut packed = BTreeMap::new();
        let mut x = self.padding;
        let mut y = self.padding;
        let mut row_height = 0_u32;

        for glyph in glyphs {
            if packed.contains_key(&glyph.character) {
                return Err(FontError::DuplicateGlyph(glyph.character));
            }
            let expected = usize::try_from(glyph.width)
                .ok()
                .and_then(|width| {
                    usize::try_from(glyph.height)
                        .ok()
                        .and_then(|height| width.checked_mul(height))
                })
                .ok_or(FontError::InvalidAtlasSize)?;
            if glyph.coverage.len() != expected {
                return Err(FontError::InvalidGlyphPixels {
                    character: glyph.character,
                    actual: glyph.coverage.len(),
                    expected,
                });
            }
            if !glyph.advance.is_finite()
                || !glyph.bearing_x.is_finite()
                || !glyph.bearing_y.is_finite()
                || glyph.advance < 0.0
            {
                return Err(FontError::InvalidGlyphMetrics(glyph.character));
            }

            let position = if glyph.width == 0 || glyph.height == 0 {
                [0, 0]
            } else {
                if glyph.width.saturating_add(self.padding.saturating_mul(2)) > self.width
                    || glyph.height.saturating_add(self.padding.saturating_mul(2)) > self.height
                {
                    return Err(FontError::AtlasFull);
                }
                if x.saturating_add(glyph.width).saturating_add(self.padding) > self.width {
                    x = self.padding;
                    y = y.saturating_add(row_height).saturating_add(self.padding);
                    row_height = 0;
                }
                if y.saturating_add(glyph.height).saturating_add(self.padding) > self.height {
                    return Err(FontError::AtlasFull);
                }
                let position = [x, y];
                copy_glyph(self.width, &mut pixels, position, glyph)?;
                x = x.saturating_add(glyph.width).saturating_add(self.padding);
                row_height = row_height.max(glyph.height);
                position
            };

            let uv_min = [
                position[0] as f32 / self.width as f32,
                position[1] as f32 / self.height as f32,
            ];
            let uv_max = [
                position[0].saturating_add(glyph.width) as f32 / self.width as f32,
                position[1].saturating_add(glyph.height) as f32 / self.height as f32,
            ];
            packed.insert(
                glyph.character,
                GlyphMetric {
                    width: glyph.width,
                    height: glyph.height,
                    advance: glyph.advance,
                    bearing_x: glyph.bearing_x,
                    bearing_y: glyph.bearing_y,
                    uv_min,
                    uv_max,
                    atlas_position: position,
                },
            );
        }

        Ok(GlyphAtlas {
            key,
            width: self.width,
            height: self.height,
            pixels,
            metrics,
            glyphs: packed,
        })
    }
}

fn copy_glyph(
    atlas_width: u32,
    target: &mut [u8],
    position: [u32; 2],
    glyph: &GlyphBitmap,
) -> Result<(), FontError> {
    let width = usize::try_from(glyph.width).map_err(|_| FontError::InvalidAtlasSize)?;
    let atlas_width = usize::try_from(atlas_width).map_err(|_| FontError::InvalidAtlasSize)?;
    let x = usize::try_from(position[0]).map_err(|_| FontError::InvalidAtlasSize)?;
    let y = usize::try_from(position[1]).map_err(|_| FontError::InvalidAtlasSize)?;
    for row in 0..usize::try_from(glyph.height).map_err(|_| FontError::InvalidAtlasSize)? {
        let source = row.checked_mul(width).ok_or(FontError::InvalidAtlasSize)?;
        let destination = (y + row)
            .checked_mul(atlas_width)
            .and_then(|offset| offset.checked_add(x))
            .ok_or(FontError::InvalidAtlasSize)?;
        target[destination..destination + width]
            .copy_from_slice(&glyph.coverage[source..source + width]);
    }
    Ok(())
}
