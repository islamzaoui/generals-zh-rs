//! State for the SAGE gadget controls.
//!
//! Control state follows the pinned Generals gadget callbacks. Platform input,
//! rendering, and game-shell callback dispatch remain outside sage-ui.

mod combo_box;
mod entry_field;
mod input;
mod list_box;
mod tab_control;
#[cfg(test)]
mod tests;

pub use combo_box::{ComboBoxConfig, ComboBoxItem};
pub use entry_field::{EntryFieldConfig, EntryFilter};
pub use tab_control::{MAX_TAB_PANES, TabControlConfig, TabEdge, TabOrientation};
pub use input::{GadgetInput, GadgetKey, GadgetKeyState, GadgetMessage};
pub use list_box::{ListBoxCell, ListBoxConfig};

use combo_box::ComboBoxState;
use entry_field::EntryFieldState;
use list_box::ListBoxState;
use tab_control::TabControlState;

use crate::{
    window_style::{WindowStatus, WindowStyle, WindowType},
    wnd::WindowDefinition,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SliderAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum GadgetBehavior {
    StaticText,
    PushButton {
        check_like: bool,
        on_mouse_down: bool,
        selected: bool,
        pressed: bool,
        right_pressed: bool,
    },
    CheckBox {
        checked: bool,
    },
    RadioButton {
        selected: bool,
        group: i32,
        screen: i32,
    },
    Slider {
        axis: SliderAxis,
        min: i32,
        max: i32,
        value: i32,
        dragging: bool,
        keyboard_adjusting: bool,
        thumb_extent: i32,
    },
    ProgressBar {
        progress: u8,
    },
    EntryField(EntryFieldState),
    ListBox(ListBoxState),
    ComboBox(ComboBoxState),
    TabControl(TabControlState),
    Unsupported,
}

/// A parsed WND control's mutable, renderer-independent state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gadget {
    pub(super) behavior: GadgetBehavior,
    label: String,
    mouse_track: bool,
    right_click: bool,
    hovered: bool,
}

/// Errors returned by typed gadget setters.
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub enum GadgetError {
    /// Operation requires a control of another kind.
    #[error("operation is not supported by this gadget type")]
    WrongType,
    /// Slider minimum is greater than its maximum.
    #[error("slider minimum {min} exceeds maximum {max}")]
    InvalidSliderRange {
        /// Requested minimum.
        min: i32,
        /// Requested maximum.
        max: i32,
    },
    /// Progress values must be in the inclusive range 0..=100.
    #[error("progress value {0} is outside 0..=100")]
    InvalidProgress(i32),
    /// The list-box row height, visible row count, or capacity is invalid.
    #[error("list-box configuration requires positive capacity, visible rows, and row height")]
    InvalidListBoxConfig,
    /// The list box has reached its configured capacity.
    #[error("list box is full")]
    ListBoxFull,
    /// A requested list-box column is outside the configured column range.
    #[error("list-box column {0} is out of range")]
    InvalidListBoxColumn(usize),
    /// A requested list-box index is outside the current item range.
    #[error("list-box item index {0} is out of range")]
    InvalidListBoxIndex(usize),
    /// A combo-box maximum character count or display-row count is zero.
    #[error("combo-box character and display limits must be positive")]
    InvalidComboBoxConfig,
    /// A selected combo-box index is outside the option list.
    #[error("combo-box item index {0} is out of range")]
    InvalidComboBoxIndex(usize),
    /// Tab dimensions/border are invalid or the pane count exceeds eight.
    #[error("tab-control configuration is invalid")]
    InvalidTabControlConfig,
    /// A tab index is outside the configured pane count.
    #[error("tab index {0} is outside the configured pane count")]
    InvalidTabIndex(usize),
}

/// The concrete control family represented by a gadget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GadgetType {
    /// Static, non-editable text.
    StaticText,
    /// Momentary or check-like push button.
    PushButton,
    /// Two-state checkbox.
    CheckBox,
    /// Mutually exclusive radio button.
    RadioButton,
    /// Horizontal slider.
    HorizontalSlider,
    /// Vertical slider.
    VerticalSlider,
    /// Percentage progress indicator.
    ProgressBar,
    /// Editable text field.
    EntryField,
    /// Scrollable list of text rows.
    ListBox,
    /// Editable or selection-only option control.
    ComboBox,
    /// Multi-pane control with a selectable tab strip.
    TabControl,
    /// Control type not yet implemented by this Phase 3.4 slice.
    Unsupported,
}

impl Gadget {
    /// Creates the initial runtime state for one parsed WND definition.
    #[must_use]
    pub(crate) fn from_definition(definition: &WindowDefinition) -> Self {
        let behavior = match definition.window_type {
            Some(WindowType::StaticText) => GadgetBehavior::StaticText,
            Some(WindowType::PushButton) => {
                let check_like = definition.status.contains(WindowStatus::CHECK_LIKE);
                GadgetBehavior::PushButton {
                    check_like,
                    on_mouse_down: check_like
                        || definition.status.contains(WindowStatus::ON_MOUSE_DOWN),
                    selected: false,
                    pressed: false,
                    right_pressed: false,
                }
            }
            Some(WindowType::CheckBox) => GadgetBehavior::CheckBox { checked: false },
            Some(WindowType::RadioButton) => GadgetBehavior::RadioButton {
                selected: false,
                group: 0,
                screen: 0,
            },
            Some(WindowType::HorizontalSlider) => GadgetBehavior::Slider {
                axis: SliderAxis::Horizontal,
                min: 0,
                max: 100,
                value: 0,
                dragging: false,
                keyboard_adjusting: false,
                thumb_extent: 13,
            },
            Some(WindowType::VerticalSlider) => GadgetBehavior::Slider {
                axis: SliderAxis::Vertical,
                min: 0,
                max: 100,
                value: 0,
                dragging: false,
                keyboard_adjusting: false,
                thumb_extent: 13,
            },
            Some(WindowType::ProgressBar) => GadgetBehavior::ProgressBar { progress: 0 },
            Some(WindowType::EntryField) => {
                GadgetBehavior::EntryField(EntryFieldState::with_text(definition.text_label.clone()))
            },
            Some(WindowType::ScrollListBox) => GadgetBehavior::ListBox(ListBoxState::default()),
            Some(WindowType::ComboBox) => GadgetBehavior::ComboBox(ComboBoxState::default()),
            Some(WindowType::TabControl) => {
                GadgetBehavior::TabControl(TabControlState::with_pane_count(definition.children.len()))
            }
            _ => GadgetBehavior::Unsupported,
        };

        Self {
            behavior,
            label: definition.text_label.clone(),
            mouse_track: definition.style.contains(WindowStyle::MOUSE_TRACK),
            right_click: definition.status.contains(WindowStatus::RIGHT_CLICK),
            hovered: false,
        }
    }

    /// Returns the gadget family.
    #[must_use]
    pub const fn gadget_type(&self) -> GadgetType {
        match &self.behavior {
            GadgetBehavior::StaticText => GadgetType::StaticText,
            GadgetBehavior::PushButton { .. } => GadgetType::PushButton,
            GadgetBehavior::CheckBox { .. } => GadgetType::CheckBox,
            GadgetBehavior::RadioButton { .. } => GadgetType::RadioButton,
            GadgetBehavior::Slider {
                axis: SliderAxis::Horizontal,
                ..
            } => GadgetType::HorizontalSlider,
            GadgetBehavior::Slider {
                axis: SliderAxis::Vertical,
                ..
            } => GadgetType::VerticalSlider,
            GadgetBehavior::ProgressBar { .. } => GadgetType::ProgressBar,
            GadgetBehavior::EntryField(_) => GadgetType::EntryField,
            GadgetBehavior::ListBox(_) => GadgetType::ListBox,
            GadgetBehavior::ComboBox(_) => GadgetType::ComboBox,
            GadgetBehavior::TabControl(_) => GadgetType::TabControl,
            GadgetBehavior::Unsupported => GadgetType::Unsupported,
        }
    }

    /// Returns the current label text.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Replaces the current label without changing the parsed WND definition.
    pub fn set_label(&mut self, label: impl Into<String>) {
        self.label = label.into();
    }

    /// Returns whether the pointer is currently inside this gadget.
    #[must_use]
    pub const fn is_hovered(&self) -> bool {
        self.hovered
    }

    /// Returns the checkbox or check-like button state.
    #[must_use]
    pub fn is_checked(&self) -> Option<bool> {
        match &self.behavior {
            GadgetBehavior::CheckBox { checked } => Some(*checked),
            GadgetBehavior::PushButton {
                check_like: true,
                selected,
                ..
            } => Some(*selected),
            _ => None,
        }
    }

    /// Sets a checkbox or check-like button state without emitting a selection message.
    ///
    /// # Errors
    ///
    /// Returns [`GadgetError::WrongType`] when this is not a checkbox or check-like button.
    pub fn set_checked(&mut self, checked: bool) -> Result<(), GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::CheckBox { checked: current } => *current = checked,
            GadgetBehavior::PushButton {
                check_like: true,
                selected,
                ..
            } => *selected = checked,
            _ => return Err(GadgetError::WrongType),
        }
        Ok(())
    }

    /// Configures the exclusive-selection group and screen for a radio button.
    ///
    /// # Errors
    ///
    /// Returns [`GadgetError::WrongType`] when this is not a radio button.
    pub fn set_radio_group(&mut self, group: i32, screen: i32) -> Result<(), GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::RadioButton {
                group: current_group,
                screen: current_screen,
                ..
            } => {
                *current_group = group;
                *current_screen = screen;
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Returns whether this radio button is selected.
    #[must_use]
    pub fn is_radio_selected(&self) -> Option<bool> {
        match &self.behavior {
            GadgetBehavior::RadioButton { selected, .. } => Some(*selected),
            _ => None,
        }
    }

    /// Sets radio selection without emitting a selection message.
    ///
    /// # Errors
    ///
    /// Returns [`GadgetError::WrongType`] when this is not a radio button.
    pub fn set_radio_selected(&mut self, selected: bool) -> Result<(), GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::RadioButton {
                selected: current, ..
            } => {
                *current = selected;
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Sets an inclusive slider range and clamps its existing position into it.
    ///
    /// # Errors
    ///
    /// Returns [`GadgetError::InvalidSliderRange`] when the minimum exceeds the maximum,
    /// or [`GadgetError::WrongType`] when this is not a slider.
    pub fn set_slider_range(&mut self, min: i32, max: i32) -> Result<(), GadgetError> {
        if min > max {
            return Err(GadgetError::InvalidSliderRange { min, max });
        }
        match &mut self.behavior {
            GadgetBehavior::Slider {
                min: current_min,
                max: current_max,
                value,
                ..
            } => {
                *current_min = min;
                *current_max = max;
                *value = (*value).clamp(min, max);
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Sets a slider position, clamped to its configured range.
    ///
    /// # Errors
    ///
    /// Returns [`GadgetError::WrongType`] when this is not a slider.
    pub fn set_slider_position(&mut self, position: i32) -> Result<(), GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::Slider {
                min, max, value, ..
            } => {
                *value = position.clamp(*min, *max);
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Returns a slider's minimum, maximum, and current position.
    #[must_use]
    pub fn slider_values(&self) -> Option<(i32, i32, i32)> {
        match &self.behavior {
            GadgetBehavior::Slider {
                min, max, value, ..
            } => Some((*min, *max, *value)),
            _ => None,
        }
    }

    /// Sets progress using the upstream percentage range of 0 through 100.
    ///
    /// # Errors
    ///
    /// Returns [`GadgetError::InvalidProgress`] outside the inclusive range 0..=100,
    /// or [`GadgetError::WrongType`] when this is not a progress bar.
    pub fn set_progress(&mut self, progress: i32) -> Result<(), GadgetError> {
        if !(0..=100).contains(&progress) {
            return Err(GadgetError::InvalidProgress(progress));
        }
        let progress =
            u8::try_from(progress).map_err(|_| GadgetError::InvalidProgress(progress))?;
        match &mut self.behavior {
            GadgetBehavior::ProgressBar { progress: current } => {
                *current = progress;
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Returns the progress percentage.
    #[must_use]
    pub fn progress(&self) -> Option<u8> {
        match &self.behavior {
            GadgetBehavior::ProgressBar { progress } => Some(*progress),
            _ => None,
        }
    }

    pub(super) fn radio_identity(&self) -> Option<(i32, i32)> {
        match &self.behavior {
            GadgetBehavior::RadioButton { group, screen, .. } if *group != 0 => {
                Some((*group, *screen))
            }
            _ => None,
        }
    }

    pub(super) fn unselect_radio(&mut self) {
        if let GadgetBehavior::RadioButton { selected, .. } = &mut self.behavior {
            *selected = false;
        }
    }
}
