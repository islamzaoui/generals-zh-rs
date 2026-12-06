//! `DisplayString` text measurement, wrapping, and glyph positioning.

// Pixel and metric extents are small integers, well inside f32's exact integer range.
#![allow(clippy::cast_precision_loss)]

use super::{FontError, GlyphAtlas, GlyphMetric};

/// Layout options corresponding to `DisplayString`'s word-wrap flags.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TextLayoutOptions {
    /// Maximum line width in display pixels; None disables wrapping.
    pub max_width: Option<f32>,
    /// Center each wrapped line within `max_width`.
    pub center_lines: bool,
    /// Break tokens longer than `max_width` at scalar boundaries.
    pub hard_wrap: bool,
}

/// One line in a laid-out display string.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextLine {
    /// First glyph index in the layout.
    pub first_glyph: usize,
    /// Number of glyphs in this line.
    pub glyph_count: usize,
    /// Measured width before horizontal centering.
    pub width: f32,
    /// Horizontal offset applied when the line is centered.
    pub offset_x: f32,
    /// Top coordinate of this line.
    pub y: f32,
}

/// One positioned glyph ready to be turned into a renderer sprite quad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionedGlyph {
    /// Character requested by the text.
    pub character: char,
    /// Character available in the atlas (may be U+FFFD or '?').
    pub raster_character: char,
    /// Top-left bitmap position in display pixels.
    pub position: [f32; 2],
    /// Bitmap dimensions in display pixels.
    pub size: [f32; 2],
    /// Top-left normalized atlas coordinate.
    pub uv_min: [f32; 2],
    /// Bottom-right normalized atlas coordinate.
    pub uv_max: [f32; 2],
}

/// Measured text and the glyph placements used by the renderer.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLayout {
    /// Positioned glyphs in draw order.
    pub glyphs: Vec<PositionedGlyph>,
    /// Per-line measurement and glyph ranges.
    pub lines: Vec<TextLine>,
    /// Width of the widest line.
    pub width: f32,
    /// Total line height.
    pub height: f32,
}

impl GlyphAtlas {
    /// Lays out text using the atlas advances and bitmap bearings.
    ///
    /// Runs of whitespace collapse to one space when wrapping is enabled.
    /// Explicit newline characters always create a new line. When hard wrapping
    /// is enabled, overlong words split at Unicode scalar boundaries.
    ///
    /// # Errors
    ///
    /// Returns [`FontError::InvalidWrapWidth`] when the configured wrap width is not
    /// finite or is not positive.
    pub fn layout_text(
        &self,
        text: &str,
        options: TextLayoutOptions,
    ) -> Result<TextLayout, FontError> {
        if options
            .max_width
            .is_some_and(|width| !width.is_finite() || width <= 0.0)
        {
            return Err(FontError::InvalidWrapWidth);
        }
        if text.is_empty() {
            return Ok(TextLayout {
                glyphs: Vec::new(),
                lines: Vec::new(),
                width: 0.0,
                height: 0.0,
            });
        }
        let paragraphs: Vec<&str> = text.split('\n').collect();
        let mut logical_lines = Vec::new();
        for paragraph in paragraphs {
            let wrapped = self.wrap_paragraph(paragraph, options);
            logical_lines.extend(wrapped);
        }
        if logical_lines.is_empty() {
            logical_lines.push(Vec::new());
        }

        let mut glyphs = Vec::new();
        let mut lines = Vec::with_capacity(logical_lines.len());
        let metrics = self.font_metrics();
        let line_height = metrics.line_height();
        let mut maximum_width = 0.0_f32;

        for (line_index, characters) in logical_lines.iter().enumerate() {
            let measured_width = characters
                .iter()
                .filter_map(|character| self.glyph(*character).map(|(_, metric)| metric.advance))
                .sum::<f32>();
            let offset_x = options.max_width.map_or(0.0, |max_width| {
                if options.center_lines {
                    ((max_width - measured_width) * 0.5).max(0.0)
                } else {
                    0.0
                }
            });
            let y = line_index as f32 * line_height;
            let first_glyph = glyphs.len();
            let mut pen_x = offset_x;

            for character in characters {
                let Some((raster_character, metric)) = self.glyph(*character) else {
                    continue;
                };
                glyphs.push(position_glyph(
                    *character,
                    raster_character,
                    metric,
                    pen_x,
                    y,
                    metrics.ascent,
                ));
                pen_x += metric.advance;
            }

            lines.push(TextLine {
                first_glyph,
                glyph_count: glyphs.len() - first_glyph,
                width: measured_width,
                offset_x,
                y,
            });
            maximum_width = maximum_width.max(measured_width);
        }

        Ok(TextLayout {
            glyphs,
            width: maximum_width,
            height: lines.len() as f32 * line_height,
            lines,
        })
    }

    /// Measures a prefix by scalar count, excluding newline advances like `W3DDisplayString`.
    #[must_use]
    pub fn measure_prefix(&self, text: &str, character_count: Option<usize>) -> f32 {
        text.chars()
            .take(character_count.unwrap_or(usize::MAX))
            .filter(|character| *character != '\n')
            .filter_map(|character| self.glyph(character).map(|(_, metric)| metric.advance))
            .sum()
    }

    fn wrap_paragraph(&self, paragraph: &str, options: TextLayoutOptions) -> Vec<Vec<char>> {
        let Some(max_width) = options.max_width else {
            return vec![expand_tabs(paragraph)];
        };
        if paragraph.is_empty() {
            return vec![Vec::new()];
        }

        let space = self.glyph(' ').map_or(0.0, |(_, metric)| metric.advance);
        let mut result = Vec::new();
        let mut line = Vec::new();
        let mut line_width = 0.0_f32;

        for word in paragraph.split_whitespace() {
            let word_width = self.measure_prefix(word, None);
            let separator_width = if line.is_empty() { 0.0 } else { space };
            if !line.is_empty() && line_width + separator_width + word_width > max_width {
                result.push(std::mem::take(&mut line));
                line_width = 0.0;
            }
            if options.hard_wrap && word_width > max_width {
                if !line.is_empty() {
                    result.push(std::mem::take(&mut line));
                    line_width = 0.0;
                }
                for character in word.chars() {
                    let advance = self
                        .glyph(character)
                        .map_or(0.0, |(_, metric)| metric.advance);
                    if !line.is_empty() && line_width + advance > max_width {
                        result.push(std::mem::take(&mut line));
                        line_width = 0.0;
                    }
                    line.push(character);
                    line_width += advance;
                }
                continue;
            }

            if !line.is_empty() {
                line.push(' ');
                line_width += space;
            }
            line.extend(word.chars());
            line_width += word_width;
        }
        if !line.is_empty() || result.is_empty() {
            result.push(line);
        }
        result
    }
}

fn position_glyph(
    character: char,
    raster_character: char,
    metric: GlyphMetric,
    pen_x: f32,
    line_y: f32,
    ascent: f32,
) -> PositionedGlyph {
    PositionedGlyph {
        character,
        raster_character,
        position: [pen_x + metric.bearing_x, line_y + ascent - metric.bearing_y],
        size: [metric.width as f32, metric.height as f32],
        uv_min: metric.uv_min,
        uv_max: metric.uv_max,
    }
}

fn expand_tabs(text: &str) -> Vec<char> {
    let mut result = Vec::new();
    for character in text.chars() {
        if character == '\t' {
            result.extend([' ', ' ', ' ', ' ']);
        } else {
            result.push(character);
        }
    }
    result
}
