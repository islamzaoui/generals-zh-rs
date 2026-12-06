//! Input events and control transitions for SAGE gadgets.

use super::{Gadget, GadgetBehavior, SliderAxis};

mod keyboard;
use crate::window_manager::{WindowBounds, WindowPoint};

/// A platform-neutral key action understood by interactive gadgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GadgetKey {
    /// Activate the focused control (Enter or Space).
    Activate,
    /// Move focus forward through the registered tab order.
    FocusNext,
    /// Move focus backward through the registered tab order.
    FocusPrevious,
    /// Increase a slider value.
    Increase,
    /// Decrease a slider value.
    Decrease,
    /// Remove the previous character from an entry field.
    Backspace,
    /// Move selection to the preceding list row.
    MoveUp,
    /// Move selection to the following list row.
    MoveDown,
    /// Move selection to the preceding tab.
    MoveLeft,
    /// Move selection to the following tab.
    MoveRight,
    /// A key not interpreted by this control.
    Other(u8),
}

/// Whether a keyboard key is being pressed or released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GadgetKeyState {
    /// Key press edge.
    Down,
    /// Key release edge.
    Up,
}

/// Input delivered after the window manager has selected a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GadgetInput {
    /// Pointer entered the gadget's hit region.
    PointerEnter,
    /// Pointer left the gadget's hit region.
    PointerLeave,
    /// Mouse wheel movement over a scroll-list control; positive values scroll up.
    MouseWheel {
        /// Signed wheel steps; positive values scroll up.
        delta: i32,
    },
    /// Primary button pressed.
    LeftButtonDown {
        /// Pointer position in display pixels.
        position: WindowPoint,
    },
    /// Primary button released.
    LeftButtonUp {
        /// Pointer position in display pixels.
        position: WindowPoint,
    },
    /// Pointer moved while the primary button is held.
    LeftDrag {
        /// Pointer position in display pixels.
        position: WindowPoint,
    },
    /// Secondary button pressed.
    RightButtonDown,
    /// Secondary button released.
    RightButtonUp,
    /// Insert a character into the focused entry field.
    Character(char),
    /// Commit the text currently held by an entry field or editable combo box.
    CommitText,
    /// Toggle a combo-box drop-down.
    ToggleDropDown,
    /// Select the indexed combo-box option.
    SelectComboItem {
        /// Index of the option to select.
        index: usize,
    },
    /// Keyboard action sent to the focused gadget.
    Key {
        /// Abstract key action.
        key: GadgetKey,
        /// Press or release edge.
        state: GadgetKeyState,
    },
}

/// A typed notification for the game-shell callback layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GadgetMessage {
    /// Mouse-tracked gadget received pointer entry.
    MouseEntering,
    /// Mouse-tracked gadget received pointer exit.
    MouseLeaving,
    /// Button, checkbox, or radio control was selected.
    Selected,
    /// A right-button selection was accepted.
    SelectedRight,
    /// A control reports a pointer drag.
    LeftDrag,
    /// Slider value changed while tracking.
    SliderTrack {
        /// Configured minimum.
        min: i32,
        /// Configured maximum.
        max: i32,
        /// New slider position.
        position: i32,
    },
    /// Slider tracking finished.
    SliderDone {
        /// Configured minimum.
        min: i32,
        /// Configured maximum.
        max: i32,
        /// Final slider position.
        position: i32,
    },
    /// Control requests the next item in the registered tab order.
    FocusNext,
    /// Control requests the previous item in the registered tab order.
    FocusPrevious,
    /// Entry-field text changed after typed input or deletion.
    TextChanged,
    /// Entry-field text was committed by the shell input layer.
    TextCommitted,
    /// A list-box selection changed.
    ListSelectionChanged,
    /// A list box changed its first visible row after wheel input.
    ListScrolled {
        /// New first visible row.
        offset: usize,
    },
    /// A list-box item was activated with Enter/Space.
    ListDoubleClicked {
        /// Index of the activated row.
        index: usize,
    },
    /// A combo-box drop-down was opened.
    DropDownOpened,
    /// A combo-box drop-down was closed.
    DropDownClosed,
    /// The editable combo-box text changed.
    ComboTextChanged,
    /// The editable combo-box text was committed.
    ComboTextCommitted,
    /// A combo-box option was selected.
    ComboSelectionChanged {
        /// Index of the newly selected option.
        index: usize,
    },
    /// The active tab pane changed.
    TabChanged {
        /// Index of the newly active tab.
        index: usize,
    },
}

impl Gadget {
    /// Applies one input event and returns the resulting game-facing messages.
    pub(crate) fn handle_input(
        &mut self,
        input: GadgetInput,
        bounds: WindowBounds,
    ) -> Vec<GadgetMessage> {
        match input {
            GadgetInput::PointerEnter => pointer_enter(self),
            GadgetInput::PointerLeave => pointer_leave(self),
            GadgetInput::MouseWheel { delta } => self.list_box_wheel(delta).unwrap_or_default(),
            GadgetInput::LeftButtonDown { position } => left_button_down(self, position, bounds),
            GadgetInput::LeftButtonUp { position } => left_button_up(self, position, bounds),
            GadgetInput::LeftDrag { position } => left_drag(self, position, bounds),
            GadgetInput::RightButtonDown => right_button_down(self),
            GadgetInput::RightButtonUp => right_button_up(self),
            GadgetInput::Character(character) => {
                if let Some(messages) = self.combo_box_character(character) {
                    return messages;
                }
                self.append_entry_character(character)
                    .filter(|changed| *changed)
                    .map_or_else(Vec::new, |_| vec![GadgetMessage::TextChanged])
            }
            GadgetInput::CommitText => {
                if let Some(messages) = self.combo_box_commit() {
                    messages
                } else if matches!(&self.behavior, GadgetBehavior::EntryField(_)) {
                    vec![GadgetMessage::TextCommitted]
                } else {
                    Vec::new()
                }
            }
            GadgetInput::ToggleDropDown => self.toggle_combo_box_input(),
            GadgetInput::SelectComboItem { index } => {
                self.combo_box_choose(index).unwrap_or_default()
            }
            GadgetInput::Key { key, state } => {
                if let Some(messages) = self.entry_key(key, state) {
                    return messages;
                }
                if let Some(messages) = self.list_box_key(key, state) {
                    return messages;
                }
                if let Some(messages) = self.combo_box_key(key, state) {
                    return messages;
                }
                if let Some(messages) = self.tab_control_key(key, state) {
                    return messages;
                }
                let mut messages = Vec::new();
                keyboard::handle_key(&mut self.behavior, key, state, &mut messages);
                messages
            }
        }
    }

    fn toggle_combo_box_input(&mut self) -> Vec<GadgetMessage> {
        let Some(open) = self.combo_box_is_open() else {
            return Vec::new();
        };
        match self.set_combo_box_open(!open) {
            Ok(true) if open => vec![GadgetMessage::DropDownClosed],
            Ok(true) => vec![GadgetMessage::DropDownOpened],
            Ok(false) | Err(_) => Vec::new(),
        }
    }
}

fn pointer_enter(gadget: &mut Gadget) -> Vec<GadgetMessage> {
    gadget.hovered = true;
    if gadget.mouse_track {
        vec![GadgetMessage::MouseEntering]
    } else {
        Vec::new()
    }
}

fn pointer_leave(gadget: &mut Gadget) -> Vec<GadgetMessage> {
    gadget.hovered = false;
    if let GadgetBehavior::PushButton {
        check_like: false,
        pressed,
        right_pressed,
        ..
    } = &mut gadget.behavior
    {
        *pressed = false;
        *right_pressed = false;
    }
    if gadget.mouse_track {
        vec![GadgetMessage::MouseLeaving]
    } else {
        Vec::new()
    }
}

fn left_button_down(
    gadget: &mut Gadget,
    position: WindowPoint,
    bounds: WindowBounds,
) -> Vec<GadgetMessage> {
    if let Some(messages) = gadget.tab_control_pointer_down(position, bounds) {
        return messages;
    }
    let mut messages = Vec::new();
    let mut update_slider = false;
    match &mut gadget.behavior {
        GadgetBehavior::PushButton {
            check_like,
            on_mouse_down,
            selected,
            pressed,
            ..
        } => {
            if *check_like {
                *selected = !*selected;
                messages.push(GadgetMessage::Selected);
            } else {
                *pressed = true;
                if *on_mouse_down {
                    messages.push(GadgetMessage::Selected);
                }
            }
        }
        GadgetBehavior::Slider { dragging, .. } => {
            *dragging = true;
            update_slider = true;
        }
        _ => {}
    }
    if update_slider {
        push_slider_track(&mut gadget.behavior, position, bounds, &mut messages);
    }
    messages
}

fn left_drag(
    gadget: &mut Gadget,
    position: WindowPoint,
    bounds: WindowBounds,
) -> Vec<GadgetMessage> {
    if matches!(
        &gadget.behavior,
        GadgetBehavior::Slider { dragging: true, .. }
    ) {
        let mut messages = Vec::new();
        push_slider_track(&mut gadget.behavior, position, bounds, &mut messages);
        return messages;
    }
    if matches!(
        &gadget.behavior,
        GadgetBehavior::PushButton { pressed: true, .. }
            | GadgetBehavior::CheckBox { .. }
            | GadgetBehavior::RadioButton { .. }
    ) {
        vec![GadgetMessage::LeftDrag]
    } else {
        Vec::new()
    }
}

fn left_button_up(
    gadget: &mut Gadget,
    position: WindowPoint,
    bounds: WindowBounds,
) -> Vec<GadgetMessage> {
    if let Some(messages) = gadget.combo_box_pointer_up(position, bounds) {
        return messages;
    }
    if let Some(messages) = gadget.list_box_pointer_up(position, bounds) {
        return messages;
    }
    if matches!(
        &gadget.behavior,
        GadgetBehavior::Slider { dragging: true, .. }
    ) {
        update_slider_position(&mut gadget.behavior, position, bounds);
        if let GadgetBehavior::Slider {
            min,
            max,
            value,
            dragging,
            ..
        } = &mut gadget.behavior
        {
            *dragging = false;
            return vec![GadgetMessage::SliderDone {
                min: *min,
                max: *max,
                position: *value,
            }];
        }
        return Vec::new();
    }

    let mut messages = Vec::new();
    match &mut gadget.behavior {
        GadgetBehavior::PushButton {
            check_like: false,
            on_mouse_down,
            pressed,
            ..
        } if *pressed => {
            *pressed = false;
            if !*on_mouse_down && bounds.contains(position) {
                messages.push(GadgetMessage::Selected);
            }
        }
        GadgetBehavior::CheckBox { checked }
            if gadget.hovered && bounds.contains(position) =>
        {
            *checked = !*checked;
            messages.push(GadgetMessage::Selected);
        }
        GadgetBehavior::RadioButton { selected, .. }
            if !*selected && bounds.contains(position) =>
        {
            *selected = true;
            messages.push(GadgetMessage::Selected);
        }
        _ => {}
    }
    messages
}

fn right_button_down(gadget: &mut Gadget) -> Vec<GadgetMessage> {
    if gadget.right_click {
        if let GadgetBehavior::PushButton { right_pressed, .. } = &mut gadget.behavior {
            *right_pressed = true;
        }
    }
    Vec::new()
}

fn right_button_up(gadget: &mut Gadget) -> Vec<GadgetMessage> {
    if !gadget.right_click {
        return Vec::new();
    }
    match &mut gadget.behavior {
        GadgetBehavior::PushButton {
            right_pressed, ..
        } if *right_pressed => {
            *right_pressed = false;
            vec![GadgetMessage::SelectedRight]
        }
        GadgetBehavior::CheckBox { checked } if *checked => {
            *checked = false;
            vec![GadgetMessage::SelectedRight]
        }
        _ => Vec::new(),
    }
}


fn push_slider_track(
    behavior: &mut GadgetBehavior,
    point: WindowPoint,
    bounds: WindowBounds,
    messages: &mut Vec<GadgetMessage>,
) {
    let (min, max, previous) = match &*behavior {
        GadgetBehavior::Slider {
            min, max, value, ..
        } => (*min, *max, *value),
        _ => return,
    };
    update_slider_position(behavior, point, bounds);
    if let GadgetBehavior::Slider { value, .. } = &*behavior {
        if *value != previous {
            messages.push(GadgetMessage::SliderTrack {
                min,
                max,
                position: *value,
            });
        }
    }
}

fn update_slider_position(
    behavior: &mut GadgetBehavior,
    point: WindowPoint,
    bounds: WindowBounds,
) {
    let GadgetBehavior::Slider {
        axis,
        min,
        max,
        value,
        thumb_extent,
        ..
    } = behavior
    else {
        return;
    };
    if min == max {
        *value = *min;
        return;
    }

    let span = match axis {
        SliderAxis::Horizontal => bounds.width.saturating_sub(*thumb_extent),
        SliderAxis::Vertical => bounds.height.saturating_sub(*thumb_extent),
    }
    .max(0);
    if span == 0 {
        *value = *min;
        return;
    }

    let offset = match axis {
        SliderAxis::Horizontal => {
            point.x.saturating_sub(bounds.x).saturating_sub(*thumb_extent / 2)
        }
        SliderAxis::Vertical => bounds
            .height
            .saturating_sub(point.y.saturating_sub(bounds.y))
            .saturating_sub(*thumb_extent / 2),
    }
    .clamp(0, span);

    let range = i64::from(*max) - i64::from(*min);
    let numerator = i64::from(offset) * range;
    let rounded = (numerator + i64::from(span) / 2) / i64::from(span);
    let resolved = i64::from(*min) + rounded;
    *value = i32::try_from(resolved).unwrap_or(*max);
}
