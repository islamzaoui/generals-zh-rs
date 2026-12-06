//! `DisplayString` value state, editing, and layout-option plumbing.
//!
//! Split from `font.rs` to keep each module under the file-length limit.

use super::{FontError, FontKey, FontLibrary, TextLayout, TextLayoutOptions};

/// Mutable text value and layout options, corresponding to `DisplayString`.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayString {
    text: String,
    font: Option<FontKey>,
    word_wrap: Option<f32>,
    center_wrapped_lines: bool,
    use_hotkey: bool,
    hard_word_wrap: bool,
    revision: u64,
}

impl DisplayString {
    /// Creates a display string with a font and empty content.
    #[must_use]
    pub fn new(font: FontKey) -> Self {
        Self {
            text: String::new(),
            font: Some(font),
            word_wrap: None,
            center_wrapped_lines: false,
            use_hotkey: false,
            hard_word_wrap: false,
            revision: 0,
        }
    }

    /// Returns the text currently held by this display string.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the associated font cache key.
    #[must_use]
    pub const fn font(&self) -> Option<&FontKey> {
        self.font.as_ref()
    }

    /// Replaces the font assignment and invalidates cached layout when it changes.
    pub fn set_font(&mut self, font: Option<FontKey>) {
        if self.font != font {
            self.font = font;
            self.invalidate();
        }
    }

    /// Returns the content revision, incremented only when content or layout changes.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Replaces the text and marks cached layout dirty only when it changes.
    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.text != text {
            self.text = text;
            self.invalidate();
        }
    }

    /// Clears text, font, and layout options, matching `DisplayString::reset`.
    pub fn reset(&mut self) {
        let changed = !self.text.is_empty()
            || self.font.is_some()
            || self.word_wrap.is_some()
            || self.center_wrapped_lines
            || self.use_hotkey
            || self.hard_word_wrap;
        self.text.clear();
        self.font = None;
        self.word_wrap = None;
        self.center_wrapped_lines = false;
        self.use_hotkey = false;
        self.hard_word_wrap = false;
        if changed {
            self.invalidate();
        }
    }

    /// Appends one Unicode scalar to the current string.
    pub fn append_char(&mut self, character: char) {
        self.text.push(character);
        self.invalidate();
    }

    /// Removes the final Unicode scalar, if present.
    pub fn remove_last_char(&mut self) {
        if self.text.pop().is_some() {
            self.invalidate();
        }
    }

    /// Removes at most count trailing Unicode scalars.
    pub fn truncate_by(&mut self, count: usize) {
        let keep = self.text.chars().count().saturating_sub(count);
        self.truncate_to(keep);
    }

    /// Truncates to at most `max_length` Unicode scalars.
    pub fn truncate_to(&mut self, max_length: usize) {
        if self.text.chars().count() > max_length {
            self.text = self.text.chars().take(max_length).collect();
            self.invalidate();
        }
    }

    /// Sets the maximum word-wrap width in display pixels.
    ///
    /// # Errors
    ///
    /// Returns [`FontError::InvalidWrapWidth`] when the width is not finite or is not positive.
    pub fn set_word_wrap(&mut self, width: Option<f32>) -> Result<(), FontError> {
        if width.is_some_and(|value| !value.is_finite() || value <= 0.0) {
            return Err(FontError::InvalidWrapWidth);
        }
        if self.word_wrap != width {
            self.word_wrap = width;
            self.invalidate();
        }
        Ok(())
    }

    /// Enables or disables centered wrapped lines.
    pub fn set_word_wrap_centered(&mut self, centered: bool) {
        if self.center_wrapped_lines != centered {
            self.center_wrapped_lines = centered;
            self.invalidate();
        }
    }

    /// Enables or disables hotkey parsing on the consuming renderer.
    pub fn set_use_hotkey(&mut self, enabled: bool) {
        if self.use_hotkey != enabled {
            self.use_hotkey = enabled;
            self.invalidate();
        }
    }

    /// Enables or disables hard wrapping of words wider than the wrap width.
    pub fn set_hard_word_wrap(&mut self, enabled: bool) {
        if self.hard_word_wrap != enabled {
            self.hard_word_wrap = enabled;
            self.invalidate();
        }
    }

    /// Returns whether the consuming renderer should parse hotkey markers.
    #[must_use]
    pub const fn uses_hotkey(&self) -> bool {
        self.use_hotkey
    }

    /// Lays out the current text with the cached font atlas.
    ///
    /// # Errors
    ///
    /// Returns [`FontError::MissingDisplayStringFont`] when no font is selected,
    /// [`FontError::MissingFont`] when the selected font is not registered, and any
    /// error from [`GlyphAtlas::layout_text`].
    pub fn layout(&self, library: &FontLibrary) -> Result<TextLayout, FontError> {
        let key = self
            .font
            .as_ref()
            .ok_or(FontError::MissingDisplayStringFont)?;
        let atlas = library
            .get(key)
            .ok_or_else(|| FontError::MissingFont(key.clone()))?;
        atlas.layout_text(
            &self.text,
            TextLayoutOptions {
                max_width: self.word_wrap,
                center_lines: self.center_wrapped_lines,
                hard_wrap: self.hard_word_wrap,
            },
        )
    }

    fn invalidate(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
}
