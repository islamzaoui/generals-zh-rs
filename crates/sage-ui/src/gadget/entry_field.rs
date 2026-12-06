//! Text-entry state and its platform-neutral input rules.

use super::{Gadget, GadgetBehavior, GadgetError, GadgetMessage};

/// Character filtering applied to an entry field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EntryFilter {
    /// Accept printable Unicode characters.
    #[default]
    Any,
    /// Accept only decimal digits.
    Digits,
    /// Accept Unicode letters and numbers.
    AlphaNumeric,
    /// Accept printable ASCII characters only.
    Ascii,
}

/// Configuration corresponding to the editable text-entry properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryFieldConfig {
    /// Maximum number of Unicode scalar values accepted from typed input.
    pub max_chars: usize,
    /// Display a star for each stored character.
    pub secret: bool,
    /// Character filter used for typed input.
    pub filter: EntryFilter,
}

impl Default for EntryFieldConfig {
    fn default() -> Self {
        Self {
            max_chars: 255,
            secret: false,
            filter: EntryFilter::Any,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EntryFieldState {
    text: String,
    config: EntryFieldConfig,
}

impl Default for EntryFieldState {
    fn default() -> Self {
        Self::with_text(String::new())
    }
}

impl EntryFieldState {
    pub(super) fn with_text(text: String) -> Self {
        Self {
            text,
            config: EntryFieldConfig::default(),
        }
    }
}

impl EntryFieldState {
    fn accepts(&self, character: char) -> bool {
        if character.is_control() {
            return false;
        }
        match self.config.filter {
            EntryFilter::Any => true,
            EntryFilter::Digits => character.is_ascii_digit(),
            EntryFilter::AlphaNumeric => character.is_alphanumeric(),
            EntryFilter::Ascii => character.is_ascii(),
        }
    }

    fn append(&mut self, character: char) -> bool {
        if !self.accepts(character) || self.text.chars().count() >= self.config.max_chars {
            return false;
        }
        self.text.push(character);
        true
    }

    fn backspace(&mut self) -> bool {
        self.text.pop().is_some()
    }

    fn display_text(&self) -> String {
        if self.config.secret {
            "*".repeat(self.text.chars().count())
        } else {
            self.text.clone()
        }
    }
}

impl Gadget {
    /// Returns the stored text for an entry field.
    #[must_use]
    pub fn entry_text(&self) -> Option<&str> {
        match &self.behavior {
            GadgetBehavior::EntryField(state) => Some(&state.text),
            _ => None,
        }
    }

    /// Returns the text as displayed, masking secret fields with asterisks.
    #[must_use]
    pub fn entry_display_text(&self) -> Option<String> {
        match &self.behavior {
            GadgetBehavior::EntryField(state) => Some(state.display_text()),
            _ => None,
        }
    }

    /// Replaces the entry text programmatically.
    ///
    /// Programmatic text follows the upstream set-text path and is not truncated by
    /// the typed-input character limit.
    ///
    /// # Errors
    ///
    /// Returns `GadgetError::WrongType` when this is not an entry field.
    pub fn set_entry_text(&mut self, text: impl Into<String>) -> Result<(), GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::EntryField(state) => {
                state.text = text.into();
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Sets the maximum length, masking behavior, and character filter.
    ///
    /// # Errors
    ///
    /// Returns `GadgetError::WrongType` when this is not an entry field.
    pub fn set_entry_field_config(&mut self, config: EntryFieldConfig) -> Result<(), GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::EntryField(state) => {
                state.config = config;
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Returns the entry-field configuration.
    #[must_use]
    pub fn entry_field_config(&self) -> Option<EntryFieldConfig> {
        match &self.behavior {
            GadgetBehavior::EntryField(state) => Some(state.config),
            _ => None,
        }
    }

    pub(super) fn append_entry_character(&mut self, character: char) -> Option<bool> {
        match &mut self.behavior {
            GadgetBehavior::EntryField(state) => Some(state.append(character)),
            _ => None,
        }
    }

    pub(super) fn backspace_entry(&mut self) -> Option<bool> {
        match &mut self.behavior {
            GadgetBehavior::EntryField(state) => Some(state.backspace()),
            _ => None,
        }
    }

    pub(super) fn entry_key(
        &mut self,
        key: super::input::GadgetKey,
        state: super::input::GadgetKeyState,
    ) -> Option<Vec<GadgetMessage>> {
        if key != super::input::GadgetKey::Backspace || state != super::input::GadgetKeyState::Down
        {
            return None;
        }
        Some(if self.backspace_entry().unwrap_or(false) {
            vec![GadgetMessage::TextChanged]
        } else {
            Vec::new()
        })
    }
}
