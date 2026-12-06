//! Platform font-file loading and glyph rasterization for the SAGE UI layer.
//!
//! The backend uses OpenType TrueType outlines through `ab_glyph`. Font discovery
//! remains explicit: the launcher supplies installed or user-provided font files.

use std::{collections::BTreeMap, path::Path};

use ab_glyph::{Font, FontArc, PxScale, ScaleFont, point};

use crate::PlatformFileSystem;
use sage_ui::{FontKey, FontMetrics, GlyphBitmap, GlyphRasterizer, RasterizedFont};

/// Rasterizes glyphs from registered system or user font files.
#[derive(Default)]
pub struct PlatformFontRasterizer {
    faces: BTreeMap<(String, bool), FontArc>,
}

impl PlatformFontRasterizer {
    /// Creates an empty font registry. Register platform font files before rasterizing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads a font file and registers it under a logical face name and weight.
    ///
    /// # Errors
    /// Returns an error when the file cannot be read or does not contain a supported font.
    pub fn register_font_file(
        &mut self,
        face: &str,
        bold: bool,
        path: impl AsRef<Path>,
    ) -> Result<(), String> {
        let bytes = PlatformFileSystem::read(path.as_ref())
            .map_err(|error| format!("could not read font {}: {error}", path.as_ref().display()))?;
        self.register_font_bytes(face, bold, bytes)
    }

    /// Registers font bytes supplied by an asset VFS or platform font provider.
    ///
    /// # Errors
    /// Returns an error when the face is empty or the bytes are not a supported font.
    pub fn register_font_bytes(
        &mut self,
        face: &str,
        bold: bool,
        bytes: Vec<u8>,
    ) -> Result<(), String> {
        let key = normalize_face(face);
        if key.is_empty() {
            return Err("font face name is empty".to_owned());
        }
        let font = FontArc::try_from_vec(bytes)
            .map_err(|error| format!("invalid font data for {face:?}: {error:?}"))?;
        self.faces.insert((key, bold), font);
        Ok(())
    }

    /// Returns the number of registered face/weight variants.
    #[must_use]
    pub fn len(&self) -> usize {
        self.faces.len()
    }

    /// Returns true when no font files have been registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }
}

impl GlyphRasterizer for PlatformFontRasterizer {
    fn rasterize(&mut self, key: &FontKey, characters: &[char]) -> Result<RasterizedFont, String> {
        let face = normalize_face(&key.face);
        let font = self
            .faces
            .get(&(face.clone(), key.bold))
            .or_else(|| self.faces.get(&(face.clone(), false)))
            .ok_or_else(|| format!("font face {:?} is not registered", key.face))?;
        let scale = PxScale::from(f32::from(key.point_size));
        let scaled = font.as_scaled(scale);
        let metrics = FontMetrics {
            ascent: scaled.ascent(),
            descent: -scaled.descent(),
            line_gap: scaled.line_gap().max(0.0),
        };
        let mut glyphs = Vec::with_capacity(characters.len());
        for character in characters {
            let glyph_id = font.glyph_id(*character);
            let advance = scaled.h_advance(glyph_id);
            let glyph = glyph_id.with_scale_and_position(scale, point(0.0, 0.0));
            let Some(outlined) = font.outline_glyph(glyph) else {
                glyphs.push(GlyphBitmap {
                    character: *character,
                    width: 0,
                    height: 0,
                    coverage: Vec::new(),
                    advance,
                    bearing_x: 0.0,
                    bearing_y: 0.0,
                });
                continue;
            };
            let bounds = outlined.px_bounds();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let width = (bounds.max.x - bounds.min.x).ceil().max(0.0) as u32;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let height = (bounds.max.y - bounds.min.y).ceil().max(0.0) as u32;
            let pixel_count = usize::try_from(width)
                .ok()
                .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
                .ok_or_else(|| format!("glyph {character:?} is too large"))?;
            let mut coverage = vec![0_u8; pixel_count];
            outlined.draw(|x, y, alpha| {
                let index = (y as usize) * (width as usize) + (x as usize);
                if let Some(pixel) = coverage.get_mut(index) {
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let value = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
                    *pixel = value;
                }
            });
            glyphs.push(GlyphBitmap {
                character: *character,
                width,
                height,
                coverage,
                advance,
                bearing_x: bounds.min.x,
                bearing_y: -bounds.min.y,
            });
        }
        Ok(RasterizedFont { metrics, glyphs })
    }
}

fn normalize_face(face: &str) -> String {
    face.chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_rejects_empty_face_and_invalid_font_bytes() {
        let mut rasterizer = PlatformFontRasterizer::new();
        assert!(
            rasterizer
                .register_font_bytes("  ", false, vec![1, 2, 3])
                .is_err()
        );
        assert!(
            rasterizer
                .register_font_bytes("Example", false, vec![1, 2, 3])
                .is_err()
        );
        assert!(rasterizer.is_empty());
    }

    #[test]
    fn face_normalization_ignores_spaces_and_punctuation() {
        assert_eq!(normalize_face("Arial Unicode MS"), "arialunicodems");
        assert_eq!(normalize_face("Times-New Roman"), "timesnewroman");
    }
}
