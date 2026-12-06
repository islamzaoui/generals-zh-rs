//! Retained window ownership, lifecycle, callback routing, and draw traversal.
//!
//! Ported from Core/GameEngine/Source/GameClient/GUI/GameWindowManager.cpp,
//! GameWindow.cpp, and WindowLayout.cpp. The parser remains a separate layer:
//! this manager turns its immutable definitions into owned runtime windows.

use std::collections::{BTreeMap, VecDeque};

use crate::{
    gadget::{Gadget, GadgetError},
    window_style::{WindowStatus, WindowType},
    wnd::{LayoutDefaults, LayoutScript, WindowDefinition},
};

mod gadgets;
mod input;
mod message;
mod tree;
#[cfg(test)]
mod tests;

pub use input::{MouseButton, MouseEvent, WindowInputEvent, WindowPoint};
pub use message::{GwmMessage, GWM_USER, UnknownGwmMessage, WindowMsgData, WindowMsgHandledType};

/// Stable identity for one live window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(u64);

impl WindowId {
    /// Returns the manager-local numeric identity.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Stable identity for one loaded WND layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowLayoutId(u64);

impl WindowLayoutId {
    /// Returns the manager-local numeric identity.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Absolute screen-space bounds of a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowBounds {
    /// Left edge in display pixels.
    pub x: i32,
    /// Top edge in display pixels.
    pub y: i32,
    /// Width in display pixels.
    pub width: i32,
    /// Height in display pixels.
    pub height: i32,
}

impl WindowBounds {
    /// Returns whether a screen-space point is inside the inclusive bounds.
    #[must_use]
    pub fn contains(self, point: WindowPoint) -> bool {
        point.x >= self.x
            && point.y >= self.y
            && point.x <= self.x.saturating_add(self.width)
            && point.y <= self.y.saturating_add(self.height)
    }
}

/// Lifecycle or pointer-region notification sent to a window's system callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowSystemMessage {
    /// Window has been linked into the retained tree.
    Created,
    /// Window is being released by the manager.
    Destroying,
    /// Keyboard focus is being gained or lost.
    FocusChanged(bool),
    /// Pointer entered the window selected by hit-testing.
    MouseEntered,
    /// Pointer left the previously selected window.
    MouseLeft,
}

/// Result returned by a named window callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowCallbackResult {
    /// Callback did not handle the message.
    Ignored,
    /// Callback handled the message.
    Handled,
    /// System callback explicitly accepts or declines keyboard focus.
    WantsFocus(bool),
}

/// Lifecycle phase for a layout-level callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutCallbackPhase {
    /// Layout has been loaded and all of its windows have been created.
    Initialize,
    /// Normal per-frame layout update.
    Update,
    /// Layout is being unloaded.
    Shutdown,
}

/// Receives callback names stored in WND files and routes them to the client.
pub trait WindowCallbackDispatcher {
    /// Dispatches a window system callback.
    fn system(
        &mut self,
        _window: WindowId,
        _callback: &str,
        _message: WindowSystemMessage,
    ) -> WindowCallbackResult {
        WindowCallbackResult::Ignored
    }

    /// Dispatches a window input callback.
    fn input(
        &mut self,
        _window: WindowId,
        _callback: &str,
        _event: WindowInputEvent,
    ) -> WindowCallbackResult {
        WindowCallbackResult::Ignored
    }

    /// Resolves a WND tooltip callback after its authored hover delay.
    ///
    /// Returning None suppresses the tooltip. The default leaves the static
    /// TOOLTIPTEXT label as the fallback.
    fn tooltip(
        &mut self,
        _window: WindowId,
        _callback: &str,
        _label: &str,
    ) -> Option<String> {
        None
    }

    /// Dispatches one upstream `GWM_*` system message to a named callback.
    ///
    /// This is the lower, numeric layer beneath [`Self::system`]. Returning
    /// [`WindowMsgHandledType::Handled`] stops parent bubbling. The default
    /// implementation mirrors `GameWinDefaultSystem` by ignoring the message.
    fn system_message(
        &mut self,
        _window: WindowId,
        _callback: &str,
        _message: GwmMessage,
        _data1: WindowMsgData,
        _data2: WindowMsgData,
    ) -> WindowMsgHandledType {
        WindowMsgHandledType::Ignored
    }

    /// Dispatches one upstream `GWM_*` input message to a named callback.
    ///
    /// Returning [`WindowMsgHandledType::Handled`] stops parent bubbling. The
    /// default implementation mirrors `GameWinDefaultInput` by ignoring it.
    fn input_message(
        &mut self,
        _window: WindowId,
        _callback: &str,
        _message: GwmMessage,
        _data1: WindowMsgData,
        _data2: WindowMsgData,
    ) -> WindowMsgHandledType {
        WindowMsgHandledType::Ignored
    }

    /// Dispatches a window draw callback.
    fn draw(&mut self, _window: WindowId, _callback: &str) {}

    /// Dispatches a layout-level init, update, or shutdown callback.
    fn layout(&mut self, _layout: WindowLayoutId, _callback: &str, _phase: LayoutCallbackPhase) {}
}

/// A live window and its manager-owned links in the retained tree.
#[derive(Debug, Clone)]
pub struct GameWindow {
    id: WindowId,
    parent: Option<WindowId>,
    children: Vec<WindowId>,
    layout: WindowLayoutId,
    definition: WindowDefinition,
    gadget: Gadget,
}

impl GameWindow {
    /// Returns this window's stable identity.
    #[must_use]
    pub const fn id(&self) -> WindowId {
        self.id
    }

    /// Returns the parent, or None for a root window.
    #[must_use]
    pub const fn parent(&self) -> Option<WindowId> {
        self.parent
    }

    /// Returns child identities in front-to-back input order.
    #[must_use]
    pub fn children(&self) -> &[WindowId] {
        &self.children
    }

    /// Returns the layout that owns this window.
    #[must_use]
    pub const fn layout(&self) -> WindowLayoutId {
        self.layout
    }

    /// Returns the parsed attributes used to create this window.
    #[must_use]
    pub const fn definition(&self) -> &WindowDefinition {
        &self.definition
    }

    /// Returns the current status flags.
    #[must_use]
    pub const fn status(&self) -> WindowStatus {
        self.definition.status
    }

    /// Returns the resolved gadget type, if the WND type is known.
    #[must_use]
    pub const fn window_type(&self) -> Option<WindowType> {
        self.definition.window_type
    }
}

#[derive(Debug, Clone)]
struct WindowLayout {
    roots: Vec<WindowId>,
    defaults: LayoutDefaults,
    init: String,
    update: String,
    shutdown: String,
}

/// Errors returned by retained-window operations.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WindowManagerError {
    /// A requested window is no longer owned by this manager.
    #[error("unknown window {0:?}")]
    UnknownWindow(WindowId),
    /// A requested layout is no longer loaded.
    #[error("unknown layout {0:?}")]
    UnknownLayout(WindowLayoutId),
    /// Modal windows must be root windows.
    #[error("window {0:?} is not a root window and cannot become modal")]
    ModalWindowMustBeRoot(WindowId),
    /// Another window already owns mouse capture.
    #[error("mouse is already captured by window {0:?}")]
    MouseAlreadyCaptured(WindowId),
    /// A typed gadget operation rejected its configuration or index.
    #[error("gadget operation failed: {0}")]
    Gadget(#[from] GadgetError),
}

/// Owns the active window tree, layout lifetimes, and input focus state.
#[derive(Debug, Default)]
pub struct WindowManager {
    next_window_id: u64,
    next_layout_id: u64,
    windows: BTreeMap<WindowId, GameWindow>,
    roots: Vec<WindowId>,
    layouts: BTreeMap<WindowLayoutId, WindowLayout>,
    destroy_queue: VecDeque<WindowId>,
    keyboard_focus: Option<WindowId>,
    mouse_capture: Option<WindowId>,
    grab_window: Option<WindowId>,
    grab_button: Option<MouseButton>,
    mouse_region: Option<WindowId>,
    modal_stack: Vec<WindowId>,
    tab_order: Vec<WindowId>,
}
