//! Ported from: Core/GameEngine/Source/GameClient/GUI/GameFont.cpp and Core/GameEngine/Include/GameClient/GameFont.h.
//! Platform font-file loading and glyph rasterization for the SAGE UI layer.
//!
//! The backend uses OpenType TrueType outlines through `ab_glyph`. Font discovery
//! remains explicit: the launcher supplies installed or user-provided font files.
//! Registration APIs fail with typed [`PlatformError`]s; only the
//! `GlyphRasterizer` trait implementation itself converts to `String`,
//! because the sage-ui trait signature fixes that error type.

use std::{collections::BTreeMap, path::Path};

use ab_glyph::{Font, FontArc, PxScale, ScaleFont, point};

use crate::{PlatformError, PlatformFileSystem};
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
    ) -> Result<(), PlatformError> {
        let bytes = PlatformFileSystem::read(path.as_ref()).map_err(|error| {
            let source = match error {
                PlatformError::Io(inner) => inner,
                other => std::io::Error::other(other.to_string()),
            };
            PlatformError::FontRead {
                path: path.as_ref().display().to_string(),
                source,
            }
        })?;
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
    ) -> Result<(), PlatformError> {
        let key = normalize_face(face);
        if key.is_empty() {
            return Err(PlatformError::FontFaceEmpty);
        }
        let font = FontArc::try_from_vec(bytes).map_err(|error| PlatformError::FontInvalid {
            face: face.to_owned(),
            reason: format!("{error:?}"),
        })?;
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

impl PlatformFontRasterizer {
    fn rasterize_inner(
        &mut self,
        key: &FontKey,
        characters: &[char],
    ) -> Result<RasterizedFont, PlatformError> {
        let face = normalize_face(&key.face);
        let font = self
            .faces
            .get(&(face.clone(), key.bold))
            .or_else(|| self.faces.get(&(face.clone(), false)))
            .ok_or_else(|| PlatformError::FontNotRegistered(key.face.clone()))?;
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
                .ok_or(PlatformError::GlyphTooLarge(*character))?;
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

impl GlyphRasterizer for PlatformFontRasterizer {
    fn rasterize(&mut self, key: &FontKey, characters: &[char]) -> Result<RasterizedFont, String> {
        // The sage-ui trait fixes this error type; the typed platform
        // error is stringified at exactly this boundary.
        self.rasterize_inner(key, characters)
            .map_err(|error| error.to_string())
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

    #[test]
    fn registration_errors_are_typed() {
        let mut rasterizer = PlatformFontRasterizer::new();
        assert!(matches!(
            rasterizer.register_font_bytes("  ", false, vec![1, 2, 3]),
            Err(PlatformError::FontFaceEmpty)
        ));
        assert!(matches!(
            rasterizer.register_font_bytes("Example", false, vec![1, 2, 3]),
            Err(PlatformError::FontInvalid { .. })
        ));
        assert!(matches!(
            rasterizer.register_font_file(
                "Example",
                false,
                Path::new("this-font-file-does-not-exist-generals-zh.ttf")
            ),
            Err(PlatformError::FontRead { .. })
        ));
    }

    #[test]
    fn rasterizes_fixture_glyph_and_falls_back_bold_to_regular() {
        let mut rasterizer = PlatformFontRasterizer::new();
        rasterizer
            .register_font_bytes("Fixture", false, minimal_ttf())
            .unwrap();
        let key = FontKey::new("Fixture", 16, false).unwrap();
        let font = GlyphRasterizer::rasterize(&mut rasterizer, &key, &['A']).unwrap();
        assert_eq!(font.glyphs.len(), 1);
        let glyph = &font.glyphs[0];
        assert_eq!(glyph.character, 'A');
        assert!(glyph.advance > 0.0);
        assert!(glyph.width > 0 && glyph.height > 0);
        assert!(glyph.coverage.iter().any(|value| *value > 0));

        // Bold requested but only regular registered: upstream-style
        // fallback to the regular face (existing rasterizer behavior).
        let bold_key = FontKey::new("Fixture", 16, true).unwrap();
        let bold_font = GlyphRasterizer::rasterize(&mut rasterizer, &bold_key, &['A']).unwrap();
        assert_eq!(bold_font.glyphs[0].advance, glyph.advance);
    }

    #[test]
    fn missing_glyph_rasterizes_as_empty_notdef() {
        let mut rasterizer = PlatformFontRasterizer::new();
        rasterizer
            .register_font_bytes("Fixture", false, minimal_ttf())
            .unwrap();
        let key = FontKey::new("Fixture", 16, false).unwrap();
        // U+10FFFF is not in the fixture cmap: it maps to glyph 0, which
        // has no outline, producing an empty bitmap instead of an error.
        let font = GlyphRasterizer::rasterize(&mut rasterizer, &key, &['\u{10FFFF}']).unwrap();
        assert_eq!(font.glyphs[0].character, '\u{10FFFF}');
        assert_eq!(font.glyphs[0].width, 0);
        assert_eq!(font.glyphs[0].coverage.len(), 0);
    }

    #[test]
    fn unregistered_face_is_a_typed_error_internally() {
        let mut rasterizer = PlatformFontRasterizer::new();
        let key = FontKey::new("Nope", 16, false).unwrap();
        assert!(matches!(
            rasterizer.rasterize_inner(&key, &['A']),
            Err(PlatformError::FontNotRegistered(_))
        ));
        // Through the trait the same failure is the fixed String type.
        assert!(GlyphRasterizer::rasterize(&mut rasterizer, &key, &['A'])
            .unwrap_err()
            .contains("not registered"));
    }

    fn put_u16(out: &mut Vec<u8>, value: u16) {
        out.extend_from_slice(&value.to_be_bytes());
    }

    fn put_i16(out: &mut Vec<u8>, value: i16) {
        out.extend_from_slice(&value.to_be_bytes());
    }

    fn pad4(out: &mut Vec<u8>) {
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }

    /// Builds a minimal valid TTF: two glyphs (empty .notdef and a
    /// triangular `A`), a format-4 cmap mapping only `A`, short loca.
    /// Table checksums are left zero; `ab_glyph` does not verify them.
    #[allow(clippy::too_many_lines)]
    fn minimal_ttf() -> Vec<u8> {
        // glyf: glyph 1 = simple contour (0,0) (500,0) (250,500).
        let mut glyph1: Vec<u8> = Vec::new();
        glyph1.extend_from_slice(&1i16.to_be_bytes()); // numberOfContours
        for value in [0i16, 0, 500, 500] {
            put_i16(&mut glyph1, value); // xmin, ymin, xmax, ymax
        }
        put_u16(&mut glyph1, 2); // endPtsOfContours[0]
        put_u16(&mut glyph1, 0); // instructionLength
        glyph1.extend_from_slice(&[1, 1, 1]); // flags: on-curve, i16 coords
        for value in [0i16, 500, -250] {
            put_i16(&mut glyph1, value); // x deltas
        }
        for value in [0i16, 0, 500] {
            put_i16(&mut glyph1, value); // y deltas
        }
        let glyph1_len = glyph1.len();

        // loca (short): glyph0 empty at 0, glyph1 at 0..len (padded even).
        let mut loca: Vec<u8> = Vec::new();
        put_u16(&mut loca, 0);
        put_u16(&mut loca, 0);
        #[allow(clippy::cast_possible_truncation)]
        put_u16(&mut loca, (glyph1_len.div_ceil(2)) as u16);
        let mut glyf_data = glyph1;
        if glyf_data.len() % 2 != 0 {
            glyf_data.push(0);
        }

        // head (54 bytes): unitsPerEm 1000, locaFormat short (0).
        let mut head = vec![0u8; 54];
        head[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        head[12..16].copy_from_slice(&0x5F0F_3CF5u32.to_be_bytes()); // magic
        head[18..20].copy_from_slice(&1000u16.to_be_bytes());
        // indexToLocFormat at offset 50 stays 0 (short).

        // maxp (32 bytes, v1.0): numGlyphs 2.
        let mut maxp = vec![0u8; 32];
        maxp[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        maxp[4..6].copy_from_slice(&2u16.to_be_bytes());
        maxp[6..8].copy_from_slice(&3u16.to_be_bytes()); // maxPoints

        // hhea (36 bytes): ascent 800, descent -200, 2 hMetrics.
        let mut hhea = vec![0u8; 36];
        hhea[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        hhea[4..6].copy_from_slice(&800u16.to_be_bytes());
        hhea[6..8].copy_from_slice(&(-200i16).to_be_bytes());
        hhea[34..36].copy_from_slice(&2u16.to_be_bytes());

        // hmtx: two (advance 600, lsb).
        let mut hmtx: Vec<u8> = Vec::new();
        put_u16(&mut hmtx, 600);
        put_i16(&mut hmtx, 0);
        put_u16(&mut hmtx, 600);
        put_i16(&mut hmtx, 0);

        // cmap: one format-4 subtable, segments [A..A] and [FFFF..FFFF].
        let mut cmap: Vec<u8> = Vec::new();
        put_u16(&mut cmap, 0); // version
        put_u16(&mut cmap, 1); // numTables
        put_u16(&mut cmap, 3); // platformID (Windows)
        put_u16(&mut cmap, 1); // encodingID (Unicode BMP)
        put_u32_placeholder(&mut cmap, 12); // offset, patched below
        let subtable_start = cmap.len();
        put_u16(&mut cmap, 4); // format
        let length_at = cmap.len();
        put_u16(&mut cmap, 0); // length placeholder
        put_u16(&mut cmap, 0); // language
        put_u16(&mut cmap, 4); // segCountX2
        put_u16(&mut cmap, 4); // searchRange
        put_u16(&mut cmap, 1); // entrySelector
        put_u16(&mut cmap, 0); // rangeShift
        put_u16(&mut cmap, 0x41); // endCode[0] = 'A'
        put_u16(&mut cmap, 0xFFFF);
        put_u16(&mut cmap, 0); // reservedPad
        put_u16(&mut cmap, 0x41); // startCode[0]
        put_u16(&mut cmap, 0xFFFF);
        put_i16(&mut cmap, 1 - 0x41); // idDelta[0] -> glyph 1
        put_i16(&mut cmap, 1);
        put_u16(&mut cmap, 0); // idRangeOffset[0]
        put_u16(&mut cmap, 0);
        #[allow(clippy::cast_possible_truncation)]
        let subtable_len = (cmap.len() - subtable_start) as u16;
        cmap[length_at..length_at + 2].copy_from_slice(&subtable_len.to_be_bytes());

        // name: empty table; post: format 3.0 (32 zero bytes).
        let name = vec![0u8, 0, 0, 0, 0, 6];
        let mut post = vec![0u8; 32];
        post[0..4].copy_from_slice(&0x0003_0000u32.to_be_bytes());

        let tables: [(&[u8; 4], Vec<u8>); 9] = [
            (b"cmap", cmap),
            (b"glyf", glyf_data),
            (b"head", head),
            (b"hhea", hhea),
            (b"hmtx", hmtx),
            (b"loca", loca),
            (b"maxp", maxp),
            (b"name", name),
            (b"post", post),
        ];

        let num_tables = u16::try_from(tables.len()).unwrap_or(0);
        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        put_u16(&mut out, num_tables);
        put_u16(&mut out, 8 * num_tables); // searchRange (approx is fine)
        put_u16(&mut out, 3);
        put_u16(&mut out, 16 * num_tables - 8 * num_tables);
        let directory_at = out.len();
        out.resize(directory_at + 16 * tables.len(), 0);
        let mut records = Vec::new();
        for (tag, data) in &tables {
            pad4(&mut out);
            let offset = u32::try_from(out.len()).unwrap_or(0);
            let length = u32::try_from(data.len()).unwrap_or(0);
            records.push((*tag, offset, length));
            out.extend_from_slice(data);
        }
        for (index, (tag, offset, length)) in records.iter().enumerate() {
            let at = directory_at + index * 16;
            out[at..at + 4].copy_from_slice(tag.as_slice());
            out[at + 12..at + 16].copy_from_slice(&length.to_be_bytes());
            out[at + 8..at + 12].copy_from_slice(&offset.to_be_bytes());
        }
        out
    }

    fn put_u32_placeholder(out: &mut Vec<u8>, value: u32) {
        out.extend_from_slice(&value.to_be_bytes());
    }
}
