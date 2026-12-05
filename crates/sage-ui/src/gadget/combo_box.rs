//! Editable and selection-only combo-box state.

use super::{EntryFilter, Gadget, GadgetBehavior, GadgetError, GadgetMessage};

/// Configuration for a combo box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComboBoxConfig {
    /// Whether the current text can be edited.
    pub editable: bool,
    /// Maximum number of typed characters.
    pub max_chars: usize,
    /// Number of rows visible before the drop-down requires scrolling.
    pub max_display: usize,
    /// Filter applied to typed characters.
    pub filter: EntryFilter,
}

impl Default for ComboBoxConfig {
    fn default() -> Self {
        Self {
            editable: true,
            max_chars: 255,
            max_display: 8,
            filter: EntryFilter::Any,
        }
    }
}

/// One combo-box option and its display color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComboBoxItem {
    /// Display text for the option.
    pub text: String,
    /// Source-compatible packed color value supplied by the UI client.
    pub color: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ComboBoxState {
    items: Vec<ComboBoxItem>,
    selected: Option<usize>,
    text: String,
    config: ComboBoxConfig,
    drop_down_open: bool,
}

impl Default for ComboBoxState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected: None,
            text: String::new(),
            config: ComboBoxConfig::default(),
            drop_down_open: false,
        }
    }
}

impl ComboBoxState {
    fn append_character(&mut self, character: char) -> bool {
        if !self.config.editable
            || character.is_control()
            || self.text.chars().count() >= self.config.max_chars
        {
            return false;
        }
        let accepted = match self.config.filter {
            EntryFilter::Any => true,
            EntryFilter::Digits => character.is_ascii_digit(),
            EntryFilter::AlphaNumeric => character.is_alphanumeric(),
            EntryFilter::Ascii => character.is_ascii(),
        };
        if !accepted {
            return false;
        }
        self.text.push(character);
        self.selected = None;
        true
    }

    fn backspace(&mut self) -> bool {
        if self.config.editable && self.text.pop().is_some() {
            self.selected = None;
            true
        } else {
            false
        }
    }

    fn select(&mut self, index: Option<usize>) -> Result<bool, GadgetError> {
        if let Some(index) = index {
            if index >= self.items.len() {
                return Err(GadgetError::InvalidComboBoxIndex(index));
            }
        }
        let changed = self.selected != index;
        self.selected = index;
        if let Some(index) = index {
            self.text.clone_from(&self.items[index].text);
            self.drop_down_open = false;
        }
        Ok(changed)
    }

    fn move_selection(&mut self, delta: isize) -> bool {
        if self.items.is_empty() {
            return false;
        }
        let next = match self.selected {
            None if delta < 0 => self.items.len() - 1,
            None => 0,
            Some(current) => current
                .saturating_add_signed(delta)
                .min(self.items.len() - 1),
        };
        let changed = self.selected != Some(next);
        self.selected = Some(next);
        self.text.clone_from(&self.items[next].text);
        changed
    }
}

impl Gadget {
    /// Returns all options in source insertion order.
    #[must_use]
    pub fn combo_box_items(&self) -> Option<&[ComboBoxItem]> {
        match &self.behavior {
            GadgetBehavior::ComboBox(state) => Some(&state.items),
            _ => None,
        }
    }

    /// Returns the editable/drop-down configuration.
    #[must_use]
    pub fn combo_box_config(&self) -> Option<ComboBoxConfig> {
        match &self.behavior {
            GadgetBehavior::ComboBox(state) => Some(state.config),
            _ => None,
        }
    }

    /// Configures editability, typed length, visible rows, and character filtering.
    ///
    /// # Errors
    ///
    /// Returns WrongType for another gadget kind, or InvalidComboBoxConfig
    /// when a character limit or display-row count is zero.
    pub fn set_combo_box_config(&mut self, config: ComboBoxConfig) -> Result<(), GadgetError> {
        if config.max_chars == 0 || config.max_display == 0 {
            return Err(GadgetError::InvalidComboBoxConfig);
        }
        match &mut self.behavior {
            GadgetBehavior::ComboBox(state) => {
                state.config = config;
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Appends one option and returns its zero-based index.
    ///
    /// # Errors
    ///
    /// Returns WrongType when this is not a combo box.
    pub fn add_combo_box_item(
        &mut self,
        text: impl Into<String>,
        color: u32,
    ) -> Result<usize, GadgetError> {
        let GadgetBehavior::ComboBox(state) = &mut self.behavior else {
            return Err(GadgetError::WrongType);
        };
        state.items.push(ComboBoxItem {
            text: text.into(),
            color,
        });
        Ok(state.items.len() - 1)
    }

    /// Removes all options, clears selection and text, and closes the drop-down.
    ///
    /// # Errors
    ///
    /// Returns WrongType when this is not a combo box.
    pub fn clear_combo_box(&mut self) -> Result<(), GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::ComboBox(state) => {
                state.items.clear();
                state.selected = None;
                state.text.clear();
                state.drop_down_open = false;
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Returns the selected option index, if any.
    #[must_use]
    pub fn combo_box_selected_index(&self) -> Option<usize> {
        match &self.behavior {
            GadgetBehavior::ComboBox(state) => state.selected,
            _ => None,
        }
    }

    /// Selects an option and copies its text into the edit/display field.
    ///
    /// Passing None clears selection but leaves the current text unchanged.
    ///
    /// # Errors
    ///
    /// Returns WrongType when this is not a combo box, or InvalidComboBoxIndex
    /// when the index is outside the option list.
    pub fn select_combo_box_item(
        &mut self,
        index: Option<usize>,
    ) -> Result<bool, GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::ComboBox(state) => state.select(index),
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Returns the current combo-box text.
    #[must_use]
    pub fn combo_box_text(&self) -> Option<&str> {
        match &self.behavior {
            GadgetBehavior::ComboBox(state) => Some(&state.text),
            _ => None,
        }
    }

    /// Replaces the combo-box text without changing its option collection.
    ///
    /// # Errors
    ///
    /// Returns WrongType when this is not a combo box.
    pub fn set_combo_box_text(&mut self, text: impl Into<String>) -> Result<(), GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::ComboBox(state) => {
                state.text = text.into();
                state.selected = None;
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Returns whether the option drop-down is currently visible.
    #[must_use]
    pub fn combo_box_is_open(&self) -> Option<bool> {
        match &self.behavior {
            GadgetBehavior::ComboBox(state) => Some(state.drop_down_open),
            _ => None,
        }
    }

    /// Shows or hides the option drop-down.
    ///
    /// # Errors
    ///
    /// Returns WrongType when this is not a combo box.
    pub fn set_combo_box_open(&mut self, open: bool) -> Result<bool, GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::ComboBox(state) => {
                let changed = state.drop_down_open != open;
                state.drop_down_open = open;
                Ok(changed)
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    pub(super) fn combo_box_pointer_up(
        &mut self,
        position: crate::window_manager::WindowPoint,
        bounds: crate::window_manager::WindowBounds,
    ) -> Option<Vec<GadgetMessage>> {
        if !matches!(&self.behavior, GadgetBehavior::ComboBox(_)) {
            return None;
        }
        if !bounds.contains(position) {
            return Some(Vec::new());
        }
        let GadgetBehavior::ComboBox(state) = &mut self.behavior else {
            return Some(Vec::new());
        };
        state.drop_down_open = !state.drop_down_open;
        Some(vec![if state.drop_down_open {
            GadgetMessage::DropDownOpened
        } else {
            GadgetMessage::DropDownClosed
        }])
    }

    pub(super) fn combo_box_character(&mut self, character: char) -> Option<Vec<GadgetMessage>> {
        let GadgetBehavior::ComboBox(state) = &mut self.behavior else {
            return None;
        };
        Some(if state.append_character(character) {
            vec![GadgetMessage::ComboTextChanged]
        } else {
            Vec::new()
        })
    }

    pub(super) fn combo_box_commit(&self) -> Option<Vec<GadgetMessage>> {
        matches!(&self.behavior, GadgetBehavior::ComboBox(_))
            .then_some(vec![GadgetMessage::ComboTextCommitted])
    }

    pub(super) fn combo_box_key(
        &mut self,
        key: super::input::GadgetKey,
        key_state: super::input::GadgetKeyState,
    ) -> Option<Vec<GadgetMessage>> {
        let GadgetBehavior::ComboBox(state) = &mut self.behavior else {
            return None;
        };
        let messages = match (key, key_state) {
            (super::input::GadgetKey::MoveDown, super::input::GadgetKeyState::Down) => {
                if state.drop_down_open {
                    if state.move_selection(1) {
                        state.selected.map_or_else(Vec::new, |index| {
                            vec![GadgetMessage::ComboSelectionChanged { index }]
                        })
                    } else {
                        Vec::new()
                    }
                } else {
                    state.drop_down_open = true;
                    vec![GadgetMessage::DropDownOpened]
                }
            }
            (super::input::GadgetKey::MoveUp, super::input::GadgetKeyState::Down) => {
                if state.drop_down_open {
                    if state.move_selection(-1) {
                        state.selected.map_or_else(Vec::new, |index| {
                            vec![GadgetMessage::ComboSelectionChanged { index }]
                        })
                    } else {
                        Vec::new()
                    }
                } else {
                    state.drop_down_open = true;
                    vec![GadgetMessage::DropDownOpened]
                }
            }
            (super::input::GadgetKey::Activate, super::input::GadgetKeyState::Down) => {
                if state.drop_down_open {
                    state.drop_down_open = false;
                    vec![GadgetMessage::DropDownClosed]
                } else {
                    state.drop_down_open = true;
                    vec![GadgetMessage::DropDownOpened]
                }
            }
            (super::input::GadgetKey::Backspace, super::input::GadgetKeyState::Down) => {
                if state.backspace() {
                    vec![GadgetMessage::ComboTextChanged]
                } else {
                    Vec::new()
                }
            }
            (super::input::GadgetKey::Activate, super::input::GadgetKeyState::Up) => {
                vec![GadgetMessage::ComboTextCommitted]
            }
            _ => return None,
        };
        Some(messages)
    }

    pub(super) fn combo_box_choose(&mut self, index: usize) -> Option<Vec<GadgetMessage>> {
        let GadgetBehavior::ComboBox(state) = &mut self.behavior else {
            return None;
        };
        match state.select(Some(index)) {
            Ok(true) => Some(vec![
                GadgetMessage::ComboSelectionChanged { index },
                GadgetMessage::DropDownClosed,
            ]),
            Ok(false) => Some(Vec::new()),
            Err(_) => Some(Vec::new()),
        }
    }
}
