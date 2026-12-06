//! Typed window messages, upstream numeric ids, and message-level dispatch.
//!
//! Ported from: `Core/GameEngine/Include/GameClient/GameWindow.h`
//! (`GameWindowMessage`, `WindowMsgHandledType`, `WindowMsgData`,
//! `GameWinDefaultSystem`, `GameWinDefaultInput`),
//! `Core/GameEngine/Source/GameClient/GUI/GameWindowManager.cpp`
//! (`winSendSystemMsg`, `winSendInputMsg`), and
//! `Core/GameEngine/Source/GameClient/GUI/GameWindow.cpp`
//! (`GameWinDefaultSystem`, `GameWinDefaultInput`).
//!
//! The retained manager also has a typed callback layer
//! (`WindowSystemMessage` / `WindowInputEvent`). This module is the lower,
//! numeric-message layer that mirrors upstream `GWM_*` delivery; both layers
//! coexist so earlier consumers keep working.

use super::{
    WindowCallbackDispatcher, WindowCallbackResult, WindowId, WindowManager, WindowStatus,
};

/// Upstream `WindowMsgData` (`uintptr_t`), the two opaque message payloads.
pub type WindowMsgData = usize;

/// Value the upstream `GWM_USER` macro reserves for client messages.
pub const GWM_USER: u32 = 32_768;

/// Upstream `WindowMsgHandledType`, returned by `GWM_*` handlers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowMsgHandledType {
    /// `MSG_IGNORED`: the handler did not consume the message.
    Ignored,
    /// `MSG_HANDLED`: the handler consumed the message.
    Handled,
}

impl WindowMsgHandledType {
    /// Returns whether the message was handled.
    #[must_use]
    pub const fn is_handled(self) -> bool {
        matches!(self, Self::Handled)
    }

    /// Converts a boolean handling result into the upstream enum.
    #[must_use]
    pub const fn from_handled(handled: bool) -> Self {
        if handled {
            Self::Handled
        } else {
            Self::Ignored
        }
    }
}

impl From<WindowCallbackResult> for WindowMsgHandledType {
    fn from(result: WindowCallbackResult) -> Self {
        match result {
            WindowCallbackResult::Handled | WindowCallbackResult::WantsFocus(true) => {
                Self::Handled
            }
            WindowCallbackResult::Ignored | WindowCallbackResult::WantsFocus(false) => {
                Self::Ignored
            }
        }
    }
}

impl From<WindowMsgHandledType> for WindowCallbackResult {
    fn from(result: WindowMsgHandledType) -> Self {
        match result {
            WindowMsgHandledType::Handled => Self::Handled,
            WindowMsgHandledType::Ignored => Self::Ignored,
        }
    }
}

/// Error returned when a numeric value is not a known `GWM_*` message id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownGwmMessage(pub u32);

impl std::fmt::Display for UnknownGwmMessage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "unknown GameWindowMessage id {}", self.0)
    }
}

impl std::error::Error for UnknownGwmMessage {}

/// One upstream `GameWindowMessage` value.
///
/// The discriminants follow the declaration order in `GameWindow.h` exactly:
/// `GWM_NONE = 0` through `GWM_IME_STRING`, with `GWM_USER` as a separate
/// client base value (`32768`).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GwmMessage {
    /// `GWM_NONE`.
    None = 0,
    /// `GWM_CREATE`.
    Create,
    /// `GWM_DESTROY`.
    Destroy,
    /// `GWM_ACTIVATE`.
    Activate,
    /// `GWM_ENABLE`.
    Enable,
    /// `GWM_LEFT_DOWN`.
    LeftDown,
    /// `GWM_LEFT_UP`.
    LeftUp,
    /// `GWM_LEFT_DOUBLE_CLICK`.
    LeftDoubleClick,
    /// `GWM_LEFT_DRAG`.
    LeftDrag,
    /// `GWM_MIDDLE_DOWN`.
    MiddleDown,
    /// `GWM_MIDDLE_UP`.
    MiddleUp,
    /// `GWM_MIDDLE_DOUBLE_CLICK`.
    MiddleDoubleClick,
    /// `GWM_MIDDLE_DRAG`.
    MiddleDrag,
    /// `GWM_RIGHT_DOWN`.
    RightDown,
    /// `GWM_RIGHT_UP`.
    RightUp,
    /// `GWM_RIGHT_DOUBLE_CLICK`.
    RightDoubleClick,
    /// `GWM_RIGHT_DRAG`.
    RightDrag,
    /// `GWM_MOUSE_ENTERING`.
    MouseEntering,
    /// `GWM_MOUSE_LEAVING`.
    MouseLeaving,
    /// `GWM_WHEEL_UP`.
    WheelUp,
    /// `GWM_WHEEL_DOWN`.
    WheelDown,
    /// `GWM_CHAR`.
    Char,
    /// `GWM_SCRIPT_CREATE`.
    ScriptCreate,
    /// `GWM_INPUT_FOCUS`.
    InputFocus,
    /// `GWM_MOUSE_POS`.
    MousePos,
    /// `GWM_IME_CHAR`.
    ImeChar,
    /// `GWM_IME_STRING`.
    ImeString,
}

impl GwmMessage {
    /// Every message defined by upstream, in numeric order.
    pub const ALL: [Self; 27] = [
        Self::None,
        Self::Create,
        Self::Destroy,
        Self::Activate,
        Self::Enable,
        Self::LeftDown,
        Self::LeftUp,
        Self::LeftDoubleClick,
        Self::LeftDrag,
        Self::MiddleDown,
        Self::MiddleUp,
        Self::MiddleDoubleClick,
        Self::MiddleDrag,
        Self::RightDown,
        Self::RightUp,
        Self::RightDoubleClick,
        Self::RightDrag,
        Self::MouseEntering,
        Self::MouseLeaving,
        Self::WheelUp,
        Self::WheelDown,
        Self::Char,
        Self::ScriptCreate,
        Self::InputFocus,
        Self::MousePos,
        Self::ImeChar,
        Self::ImeString,
    ];

    /// Returns the upstream numeric id.
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    /// Converts an upstream numeric id back into a typed message.
    #[must_use]
    pub const fn from_u32(value: u32) -> Option<Self> {
        Some(match value {
            0 => Self::None,
            1 => Self::Create,
            2 => Self::Destroy,
            3 => Self::Activate,
            4 => Self::Enable,
            5 => Self::LeftDown,
            6 => Self::LeftUp,
            7 => Self::LeftDoubleClick,
            8 => Self::LeftDrag,
            9 => Self::MiddleDown,
            10 => Self::MiddleUp,
            11 => Self::MiddleDoubleClick,
            12 => Self::MiddleDrag,
            13 => Self::RightDown,
            14 => Self::RightUp,
            15 => Self::RightDoubleClick,
            16 => Self::RightDrag,
            17 => Self::MouseEntering,
            18 => Self::MouseLeaving,
            19 => Self::WheelUp,
            20 => Self::WheelDown,
            21 => Self::Char,
            22 => Self::ScriptCreate,
            23 => Self::InputFocus,
            24 => Self::MousePos,
            25 => Self::ImeChar,
            26 => Self::ImeString,
            _ => return None,
        })
    }

    /// Returns whether this id is a client message at or above `GWM_USER`.
    #[must_use]
    pub const fn is_user_message(value: u32) -> bool {
        value >= GWM_USER
    }

    /// Upstream `GameWinDefaultSystem`: the default system handler ignores.
    ///
    /// Ported from `Core/GameEngine/Source/GameClient/GUI/GameWindow.cpp`.
    #[must_use]
    pub fn default_system(
        _window: WindowId,
        _message: Self,
        _data1: WindowMsgData,
        _data2: WindowMsgData,
    ) -> WindowMsgHandledType {
        WindowMsgHandledType::Ignored
    }

    /// Upstream `GameWinDefaultInput`: the default input handler ignores.
    ///
    /// Ported from `Core/GameEngine/Source/GameClient/GUI/GameWindow.cpp`.
    #[must_use]
    pub fn default_input(
        _window: WindowId,
        _message: Self,
        _data1: WindowMsgData,
        _data2: WindowMsgData,
    ) -> WindowMsgHandledType {
        WindowMsgHandledType::Ignored
    }
}

impl TryFrom<u32> for GwmMessage {
    type Error = UnknownGwmMessage;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        Self::from_u32(value).ok_or(UnknownGwmMessage(value))
    }
}

impl From<GwmMessage> for u32 {
    fn from(message: GwmMessage) -> Self {
        message.as_u32()
    }
}

impl WindowManager {
    /// Sends one `GWM_*` system message to exactly one window.
    ///
    /// Mirrors `GameWindowManager::winSendSystemMsg`: a destroyed window ignores
    /// everything except `GWM_DESTROY`, and a missing/empty callback is ignored.
    pub fn send_system_message<D: WindowCallbackDispatcher>(
        &self,
        window: WindowId,
        message: GwmMessage,
        data1: WindowMsgData,
        data2: WindowMsgData,
        dispatcher: &mut D,
    ) -> WindowMsgHandledType {
        let Some(entry) = self.windows.get(&window) else {
            return WindowMsgHandledType::Ignored;
        };
        let destroyed = entry.definition.status.contains(WindowStatus::DESTROYED);
        if message != GwmMessage::Destroy && destroyed {
            return WindowMsgHandledType::Ignored;
        }
        let callback = entry.definition.callbacks.system.as_str();
        if callback.is_empty() {
            return WindowMsgHandledType::Ignored;
        }
        dispatcher.system_message(window, callback, message, data1, data2)
    }

    /// Sends one `GWM_*` input message to exactly one window.
    ///
    /// Mirrors `GameWindowManager::winSendInputMsg`, including the
    /// destroyed-window rule shared with `winSendSystemMsg`.
    pub fn send_input_message<D: WindowCallbackDispatcher>(
        &self,
        window: WindowId,
        message: GwmMessage,
        data1: WindowMsgData,
        data2: WindowMsgData,
        dispatcher: &mut D,
    ) -> WindowMsgHandledType {
        let Some(entry) = self.windows.get(&window) else {
            return WindowMsgHandledType::Ignored;
        };
        let destroyed = entry.definition.status.contains(WindowStatus::DESTROYED);
        if message != GwmMessage::Destroy && destroyed {
            return WindowMsgHandledType::Ignored;
        }
        let callback = entry.definition.callbacks.input.as_str();
        if callback.is_empty() {
            return WindowMsgHandledType::Ignored;
        }
        dispatcher.input_message(window, callback, message, data1, data2)
    }

    /// Sends a system message to `target`, then bubbles to parents while ignored.
    ///
    /// Mirrors the `PassMessagesToParentSystem` pattern: the handler that
    /// returns `MSG_HANDLED` stops the walk.
    pub fn bubble_system_message<D: WindowCallbackDispatcher>(
        &self,
        target: WindowId,
        message: GwmMessage,
        data1: WindowMsgData,
        data2: WindowMsgData,
        dispatcher: &mut D,
    ) -> WindowMsgHandledType {
        self.bubble_message(target, message, data1, data2, false, dispatcher)
    }

    /// Sends an input message to `target`, then bubbles to parents while ignored.
    ///
    /// Mirrors the `winProcessKey` / `winProcessMouseEvent` input walk.
    pub fn bubble_input_message<D: WindowCallbackDispatcher>(
        &self,
        target: WindowId,
        message: GwmMessage,
        data1: WindowMsgData,
        data2: WindowMsgData,
        dispatcher: &mut D,
    ) -> WindowMsgHandledType {
        self.bubble_message(target, message, data1, data2, true, dispatcher)
    }

    fn bubble_message<D: WindowCallbackDispatcher>(
        &self,
        target: WindowId,
        message: GwmMessage,
        data1: WindowMsgData,
        data2: WindowMsgData,
        input: bool,
        dispatcher: &mut D,
    ) -> WindowMsgHandledType {
        let mut current = Some(target);
        while let Some(id) = current {
            let Some(window) = self.windows.get(&id) else {
                break;
            };
            if window.definition.status.contains(WindowStatus::DESTROYED)
                && message != GwmMessage::Destroy
            {
                break;
            }
            let parent = window.parent;
            let result = if input {
                self.send_input_message(id, message, data1, data2, dispatcher)
            } else {
                self.send_system_message(id, message, data1, data2, dispatcher)
            };
            if result.is_handled() {
                return result;
            }
            current = parent;
        }
        WindowMsgHandledType::Ignored
    }
}
