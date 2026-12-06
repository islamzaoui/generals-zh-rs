//! Typed `GWM_*` input-message mapping for retained window input.
//!
//! Split from `input.rs` to keep each module under the file-length limit.

use super::super::{GwmMessage, WindowId, WindowManager, WindowMsgData};
use super::{MouseButton, WindowInputEvent};

impl WindowManager {
    /// Maps a retained input event to the upstream `GWM_*` message it carries.
    ///
    /// Hover and wheel transitions are delivered by `process_mouse`, while
    /// drags use the button that established the current grab.
    pub(super) fn gwm_for_input(
        &self,
        target: WindowId,
        event: WindowInputEvent,
    ) -> Option<GwmMessage> {
        Some(match event {
            // Upstream only forwards GWM_MOUSE_POS when `sendMousePosMessages`
            // is enabled; drags are always delivered to the grab window.
            WindowInputEvent::MouseMove { .. } => {
                if self.grab_window != Some(target) {
                    return None;
                }
                match self.grab_button? {
                    MouseButton::Left => GwmMessage::LeftDrag,
                    MouseButton::Middle => GwmMessage::MiddleDrag,
                    MouseButton::Right => GwmMessage::RightDrag,
                }
            }
            WindowInputEvent::MouseButtonDown { button, .. } => match button {
                MouseButton::Left => GwmMessage::LeftDown,
                MouseButton::Middle => GwmMessage::MiddleDown,
                MouseButton::Right => GwmMessage::RightDown,
            },
            WindowInputEvent::MouseButtonUp { button, .. } => match button {
                MouseButton::Left => GwmMessage::LeftUp,
                MouseButton::Middle => GwmMessage::MiddleUp,
                MouseButton::Right => GwmMessage::RightUp,
            },
            WindowInputEvent::MouseWheel { delta, .. } => {
                if delta == 0 {
                    return None;
                }
                if delta > 0 {
                    GwmMessage::WheelUp
                } else {
                    GwmMessage::WheelDown
                }
            }
            WindowInputEvent::Key { .. } => GwmMessage::Char,
        })
    }
}

/// Returns the upstream payload pair (`mData1`, `mData2`) for an input event.
pub(super) fn gwm_message_data(
    message: GwmMessage,
    event: WindowInputEvent,
) -> (WindowMsgData, WindowMsgData) {
    match (message, event) {
        (GwmMessage::Char, WindowInputEvent::Key { key, state }) => {
            (WindowMsgData::from(key), WindowMsgData::from(state))
        }
        _ => (0, 0),
    }
}
