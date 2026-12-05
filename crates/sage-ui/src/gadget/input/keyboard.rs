//! Keyboard transitions for buttons and sliders.

use super::{GadgetBehavior, GadgetKey, GadgetKeyState, GadgetMessage};

pub(super) fn handle_key(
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

