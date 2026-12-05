//! Input events and control transitions for SAGE gadgets.

use super::*;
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
    /// Primary button pressed.
    LeftButtonDown { position: WindowPoint },
    /// Primary button released.
    LeftButtonUp { position: WindowPoint },
    /// Pointer moved while the primary button is held.
    LeftDrag { position: WindowPoint },
    /// Secondary button pressed.
    RightButtonDown,
    /// Secondary button released.
    RightButtonUp,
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
}

impl Gadget {
    /// Applies one input event and returns the resulting game-facing messages.
    pub(crate) fn handle_input(
        &mut self,
        input: GadgetInput,
        bounds: WindowBounds,
    ) -> Vec<GadgetMessage> {
        let mut messages = Vec::new();
        match input {
            GadgetInput::PointerEnter => {
                self.hovered = true;
                if self.mouse_track {
                    messages.push(GadgetMessage::MouseEntering);
                }
            }
            GadgetInput::PointerLeave => {
                self.hovered = false;
                if let GadgetBehavior::PushButton {
                    check_like: false,
                    pressed,
                    right_pressed,
                    ..
                } = &mut self.behavior
                {
                    *pressed = false;
                    *right_pressed = false;
                }
                if self.mouse_track {
                    messages.push(GadgetMessage::MouseLeaving);
                }
            }
            GadgetInput::LeftButtonDown { position } => {
                let mut update_slider = false;
                match &mut self.behavior {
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
                    push_slider_track(&mut self.behavior, position, bounds, &mut messages);
                }
            }
            GadgetInput::LeftDrag { position } => {
                let slider_dragging = matches!(
                    &self.behavior,
                    GadgetBehavior::Slider { dragging: true, .. }
                );
                if slider_dragging {
                    push_slider_track(&mut self.behavior, position, bounds, &mut messages);
                } else if matches!(
                    &self.behavior,
                    GadgetBehavior::PushButton { pressed: true, .. }
                        | GadgetBehavior::CheckBox { .. }
                        | GadgetBehavior::RadioButton { .. }
                ) {
                    messages.push(GadgetMessage::LeftDrag);
                }
            }
            GadgetInput::LeftButtonUp { position } => {
                if matches!(
                    &self.behavior,
                    GadgetBehavior::Slider { dragging: true, .. }
                ) {
                    update_slider_position(&mut self.behavior, position, bounds);
                    if let GadgetBehavior::Slider {
                        min,
                        max,
                        value,
                        dragging,
                        ..
                    } = &mut self.behavior
                    {
                        *dragging = false;
                        messages.push(GadgetMessage::SliderDone {
                            min: *min,
                            max: *max,
                            position: *value,
                        });
                    }
                } else {
                    match &mut self.behavior {
                        GadgetBehavior::PushButton {
                            check_like: false,
                            on_mouse_down,
                            pressed,
                            ..
                        } => {
                            if *pressed {
                                *pressed = false;
                                if !*on_mouse_down && bounds.contains(position) {
                                    messages.push(GadgetMessage::Selected);
                                }
                            }
                        }
                        GadgetBehavior::CheckBox { checked } => {
                            if self.hovered && bounds.contains(position) {
                                *checked = !*checked;
                                messages.push(GadgetMessage::Selected);
                            }
                        }
                        GadgetBehavior::RadioButton { selected, .. } => {
                            if !*selected && bounds.contains(position) {
                                *selected = true;
                                messages.push(GadgetMessage::Selected);
                            }
                        }
                        _ => {}
                    }
                }
            }
            GadgetInput::RightButtonDown => {
                if self.right_click {
                    if let GadgetBehavior::PushButton { right_pressed, .. } = &mut self.behavior {
                        *right_pressed = true;
                    }
                }
            }
            GadgetInput::RightButtonUp => {
                if self.right_click {
                    match &mut self.behavior {
                        GadgetBehavior::PushButton {
                            right_pressed, ..
                        } if *right_pressed => {
                            *right_pressed = false;
                            messages.push(GadgetMessage::SelectedRight);
                        }
                        GadgetBehavior::CheckBox { checked } if *checked => {
                            *checked = false;
                            messages.push(GadgetMessage::SelectedRight);
                        }
                        _ => {}
                    }
                }
            }
            GadgetInput::Key { key, state } => {
                handle_key(&mut self.behavior, key, state, &mut messages);
            }
        }
        messages
    }
}

fn handle_key(
    behavior: &mut GadgetBehavior,
    key: GadgetKey,
    state: GadgetKeyState,
    messages: &mut Vec<GadgetMessage>,
) {
    match (key, state) {
        (GadgetKey::FocusNext, GadgetKeyState::Down) => {
            messages.push(GadgetMessage::FocusNext);
        }
        (GadgetKey::FocusPrevious, GadgetKeyState::Down) => {
            messages.push(GadgetMessage::FocusPrevious);
        }
        (GadgetKey::Activate, GadgetKeyState::Down) => match behavior {
            GadgetBehavior::PushButton {
                check_like: true,
                selected,
                ..
            } => {
                *selected = !*selected;
                messages.push(GadgetMessage::Selected);
            }
            GadgetBehavior::PushButton {
                check_like: false,
                on_mouse_down,
                pressed,
                ..
            } => {
                *pressed = true;
                if *on_mouse_down {
                    messages.push(GadgetMessage::Selected);
                }
            }
            GadgetBehavior::CheckBox { checked } => {
                *checked = !*checked;
                messages.push(GadgetMessage::Selected);
            }
            GadgetBehavior::RadioButton { selected, .. } if !*selected => {
                *selected = true;
                messages.push(GadgetMessage::Selected);
            }
            _ => {}
        },
        (GadgetKey::Activate, GadgetKeyState::Up) => {
            if let GadgetBehavior::PushButton {
                check_like: false,
                on_mouse_down: false,
                pressed,
                ..
            } = behavior
            {
                if *pressed {
                    *pressed = false;
                    messages.push(GadgetMessage::Selected);
                }
            }
        }
        (GadgetKey::Increase | GadgetKey::Decrease, GadgetKeyState::Down) => {
            if let GadgetBehavior::Slider {
                min,
                max,
                value,
                keyboard_adjusting,
                ..
            } = behavior
            {
                let next = if key == GadgetKey::Increase {
                    value.saturating_add(1)
                } else {
                    value.saturating_sub(1)
                }
                .clamp(*min, *max);
                if next != *value {
                    *value = next;
                    *keyboard_adjusting = true;
                    messages.push(GadgetMessage::SliderTrack {
                        min: *min,
                        max: *max,
                        position: *value,
                    });
                }
            }
        }
        (GadgetKey::Increase | GadgetKey::Decrease, GadgetKeyState::Up) => {
            if let GadgetBehavior::Slider {
                min,
                max,
                value,
                keyboard_adjusting,
                ..
            } = behavior
            {
                if *keyboard_adjusting {
                    *keyboard_adjusting = false;
                    messages.push(GadgetMessage::SliderDone {
                        min: *min,
                        max: *max,
                        position: *value,
                    });
                }
            }
        }
        _ => {}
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
