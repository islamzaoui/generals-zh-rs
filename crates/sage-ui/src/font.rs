//! Font definitions, rasterized glyph atlases, and display-string state.
//!
//! Ported from Core/GameEngine/Source/GameClient/GUI/GameFont.cpp,
//! DisplayString.cpp, GlobalLanguage.cpp, and the W3D display-string implementation.
//! Platform font discovery and rasterization feed this renderer-independent atlas.

// Pixel and metric extents are small integers, well inside f32's exact integer range.
#![allow(clippy::cast_precision_loss)]

mod atlas;
mod display_string;
mod layout;
#[cfg(test)]
mod tests;

pub use display_string::DisplayString;
pub use atlas::{FontMetrics, GlyphAtlas, GlyphAtlasBuilder, GlyphBitmap, GlyphMetric};
pub use layout::{PositionedGlyph, TextLayout, TextLayoutOptions, TextLine};

use std::collections::BTreeMap;

/// Font face, point size, and weight key used by the font cache.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontKey {
    /// Case-normalized face name.
    pub face: String,
    /// Resolved point size, clamped to the upstream limit.
    pub point_size: u16,
    /// Whether a bold face is requested.
    pub bold: bool,
}

impl FontKey {
    /// Builds a cache key. Empty names and non-positive sizes fail; large sizes clamp to 512.
    ///
    /// # Errors
    ///
    /// Returns [`FontError::EmptyFace`] when the trimmed face name is empty, and
    /// [`FontError::InvalidPointSize`] when `point_size` is below one.
    pub fn new(face: &str, point_size: i32, bold: bool) -> Result<Self, FontError> {
        let face = face.trim();
        if face.is_empty() {
            return Err(FontError::EmptyFace);
        }
        if point_size < 1 {
            return Err(FontError::InvalidPointSize(point_size));
        }
        let clamped = point_size.min(512);
        let point_size = u16::try_from(clamped).map_err(|_| FontError::InvalidPointSize(clamped))?;
        Ok(Self {
            face: face.to_ascii_lowercase(),
            point_size,
            bold,
        })
    }
}

/// Resolution-dependent font scaling mode from `GlobalLanguage`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResolutionFontSizeMethod {
    /// Original width scaling with a 2x upper ceiling.
    Classic,
    /// Original width scaling without an upper ceiling.
    #[default]
    ClassicNoCeiling,
    /// Scales by the smaller of width and height ratios.
    Strict,
    /// Averages width and height ratios after clamping aspect ratio to 1.0..=1.8.
    Balanced,
}

/// Font defaults and resolution policy from the `GlobalLanguage` subsystem.
#[derive(Debug, Clone, PartialEq)]
pub struct FontConfiguration {
    /// Default UI window font.
    pub default_window_font: FontKey,
    /// Default `DisplayString` font.
    pub default_display_string_font: FontKey,
    /// Default tooltip font.
    pub tooltip_font: FontKey,
    /// Local font resources mounted by the language subsystem.
    pub local_font_files: Vec<String>,
    /// Resolution scaling method from the language INI.
    pub resolution_method: ResolutionFontSizeMethod,
    /// Blend factor for resolution scaling.
    pub resolution_adjustment: f32,
    /// Whether unbreakable words use hard wrapping.
    pub use_hard_word_wrap: bool,
}

impl Default for FontConfiguration {
    fn default() -> Self {
        let regular = FontKey {
            face: "arial unicode ms".to_owned(),
            point_size: 12,
            bold: false,
        };
        Self {
            default_window_font: regular.clone(),
            default_display_string_font: regular.clone(),
            tooltip_font: FontKey {
                face: "times new roman".to_owned(),
                point_size: 12,
                bold: false,
            },
            local_font_files: Vec::new(),
            resolution_method: ResolutionFontSizeMethod::ClassicNoCeiling,
            resolution_adjustment: 0.7,
            use_hard_word_wrap: false,
        }
    }
}

impl FontConfiguration {
    /// Resolves a base point size for the target display using `GlobalLanguage`'s four modes.
    ///
    /// The baseline layout resolution is 800 x 600. Sizes are never scaled below 1.0,
    /// are rounded down like the upstream integer conversion, and are capped at 512.
    ///
    /// # Errors
    ///
    /// Returns [`FontError::InvalidPointSize`] when `base_size` is below one,
    /// [`FontError::InvalidDisplaySize`] when either display dimension is zero, and
    /// [`FontError::InvalidScale`] when the scaler is not finite or is negative.
    // The `f32` to `i32` conversion saturates, and the result is clamped to 1..=512 below.
    #[allow(clippy::cast_possible_truncation)]
    pub fn adjusted_point_size(
        &self,
        base_size: i32,
        display_width: u32,
        display_height: u32,
        adjustment_override: Option<f32>,
    ) -> Result<i32, FontError> {
        if base_size < 1 {
            return Err(FontError::InvalidPointSize(base_size));
        }
        if display_width == 0 || display_height == 0 {
            return Err(FontError::InvalidDisplaySize);
        }
        let scaler = adjustment_override.unwrap_or(self.resolution_adjustment);
        if !scaler.is_finite() || scaler < 0.0 {
            return Err(FontError::InvalidScale);
        }

        let width_scale = display_width as f32 / 800.0;
        let height_scale = display_height as f32 / 600.0;
        let factor = match self.resolution_method {
            ResolutionFontSizeMethod::Classic => {
                (1.0 + (width_scale - 1.0) * scaler).min(2.0)
            }
            ResolutionFontSizeMethod::ClassicNoCeiling => {
                1.0 + (width_scale - 1.0) * scaler
            }
            ResolutionFontSizeMethod::Strict => {
                let uniform = width_scale.min(height_scale);
                1.0 + (uniform - 1.0) * scaler
            }
            ResolutionFontSizeMethod::Balanced => {
                let aspect = display_width as f32 / display_height as f32;
                let (effective_width, effective_height) = if aspect > 1.8 {
                    (1.8 * display_height as f32, display_height as f32)
                } else if aspect < 1.0 {
                    (display_width as f32, display_width as f32)
                } else {
                    (display_width as f32, display_height as f32)
                };
                let balanced_width = effective_width / 800.0;
                let balanced_height = effective_height / 600.0;
                (f32::midpoint(balanced_width, balanced_height) - 1.0) * scaler + 1.0
            }
        };
        let adjusted = ((base_size as f32) * factor.max(1.0)).floor();
        Ok((adjusted as i32).clamp(1, 512))
    }
}

/// Errors produced while resolving fonts, packing glyphs, or laying out text.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum FontError {
    /// A font face name was empty.
    #[error("font face name is empty")]
    EmptyFace,
    /// A font point size was outside the supported range.
    #[error("font point size {0} is invalid")]
    InvalidPointSize(i32),
    /// A display resolution had a zero dimension.
    #[error("font scaling requires a non-zero display size")]
    InvalidDisplaySize,
    /// The requested font scaling factor was invalid.
    #[error("font resolution adjustment must be finite and non-negative")]
    InvalidScale,
    /// The `DisplayString` was reset and currently has no font.
    #[error("display string has no font assigned")]
    MissingDisplayStringFont,
    /// Atlas dimensions or padding were invalid.
    #[error("glyph atlas dimensions are invalid")]
    InvalidAtlasSize,
    /// A glyph bitmap did not match its declared dimensions.
    #[error("glyph {character:?} bitmap has {actual} bytes; expected {expected}")]
    InvalidGlyphPixels {
        /// Unicode scalar represented by the glyph.
        character: char,
        /// Actual number of coverage bytes.
        actual: usize,
        /// Required coverage bytes.
        expected: usize,
    },
    /// A glyph has a non-finite or negative metric.
    #[error("glyph {0:?} has invalid metrics")]
    InvalidGlyphMetrics(char),
    /// A glyph was present more than once in one atlas build.
    #[error("glyph {0:?} is duplicated")]
    DuplicateGlyph(char),
    /// The supplied glyph set does not fit in the atlas.
    #[error("glyph atlas is too small for the supplied character set")]
    AtlasFull,
    /// The same font key was registered twice.
    #[error("font {0:?} is already registered")]
    DuplicateFont(FontKey),
    /// A font key was not found.
    #[error("font {0:?} is not registered")]
    MissingFont(FontKey),
    /// A text layout received a non-positive or non-finite wrapping width.
    #[error("text wrapping width must be positive and finite")]
    InvalidWrapWidth,
    /// A platform font rasterizer could not provide glyph data.
    #[error("font rasterizer failed: {0}")]
    RasterizerFailure(String),
}

/// Rasterized glyphs and vertical metrics returned by a font backend.
#[derive(Debug, Clone, PartialEq)]
pub struct RasterizedFont {
    /// Vertical metrics used for line spacing and baseline placement.
    pub metrics: FontMetrics,
    /// Rasterized Unicode glyphs requested by the caller.
    pub glyphs: Vec<GlyphBitmap>,
}

/// Platform-specific font backend boundary.
///
/// Implementations may use DirectWrite, CoreText, `FreeType`, or another font
/// source. The UI engine only consumes deterministic bitmap/metric results.
pub trait GlyphRasterizer {
    /// Rasterizes the requested characters for a resolved font key.
    ///
    /// # Errors
    ///
    /// Returns the rasterizer's own failure message when it cannot produce the face's glyphs.
    fn rasterize(
        &mut self,
        font: &FontKey,
        characters: &[char],
    ) -> Result<RasterizedFont, String>;
}

/// A device-independent font cache keyed by face, size, and bold state.
#[derive(Debug, Default)]
pub struct FontLibrary {
    fonts: BTreeMap<FontKey, GlyphAtlas>,
}

impl FontLibrary {
    /// Registers a completed glyph atlas. Existing font resources are not overridden.
    ///
    /// # Errors
    ///
    /// Returns [`FontError::DuplicateFont`] when a font with the same key is already registered.
    pub fn register(&mut self, atlas: GlyphAtlas) -> Result<(), FontError> {
        let key = atlas.key().clone();
        if self.fonts.contains_key(&key) {
            return Err(FontError::DuplicateFont(key));
        }
        self.fonts.insert(key, atlas);
        Ok(())
    }

    /// Rasterizes and registers a font variant through a platform-supplied backend.
    ///
    /// The atlas dimensions and padding are explicit so callers can budget GPU
    /// texture memory for the supported character set.
    ///
    /// # Errors
    ///
    /// Returns [`FontError::DuplicateFont`] when `key` is already registered,
    /// [`FontError::RasterizerFailure`] when the rasterizer fails, and any error from
    /// atlas construction or registration.
    pub fn load<R: GlyphRasterizer>(
        &mut self,
        key: FontKey,
        characters: &[char],
        rasterizer: &mut R,
        atlas_width: u32,
        atlas_height: u32,
        padding: u32,
    ) -> Result<&GlyphAtlas, FontError> {
        if self.fonts.contains_key(&key) {
            return Err(FontError::DuplicateFont(key));
        }
        let glyph_data = rasterizer
            .rasterize(&key, characters)
            .map_err(FontError::RasterizerFailure)?;
        let atlas = GlyphAtlasBuilder::new(atlas_width, atlas_height, padding)
            .build(key.clone(), glyph_data.metrics, &glyph_data.glyphs)?;
        self.register(atlas)?;
        self.get(&key).ok_or(FontError::MissingFont(key))
    }

    /// Returns a font atlas by its normalized key.
    #[must_use]
    pub fn get(&self, key: &FontKey) -> Option<&GlyphAtlas> {
        self.fonts.get(key)
    }

    /// Returns the number of cached font variants.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fonts.len()
    }

    /// Returns true when no fonts are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fonts.is_empty()
    }

    /// Releases all cached font atlases, matching `FontLibrary::reset`.
    pub fn reset(&mut self) {
        self.fonts.clear();
    }
}
