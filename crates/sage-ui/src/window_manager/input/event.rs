//! Platform-neutral pointer and key event values consumed by the window manager.
//!
//! Split from `input.rs` to keep each module under the file-length limit.

/// Screen-space pointer coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowPoint {
    /// Horizontal display coordinate.
    pub x: i32,
    /// Vertical display coordinate.
    pub y: i32,
}

impl WindowPoint {
    /// Creates a screen-space pointer position.
    #[must_use]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Mouse button passed to window input callbacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    /// Primary mouse button.
    Left,
    /// Secondary mouse button.
    Right,
    /// Middle mouse button.
    Middle,
}

/// Platform-neutral mouse event consumed by the window manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseEvent {
    /// Pointer moved without a button transition.
    Moved {
        /// Pointer position in window pixels.
        position: WindowPoint,
    },
    /// A button was pressed.
    ButtonDown {
        /// Pointer position in window pixels.
        position: WindowPoint,
        /// The button that was pressed.
        button: MouseButton,
    },
    /// A button was released.
    ButtonUp {
        /// Pointer position in window pixels.
        position: WindowPoint,
        /// The button that was released.
        button: MouseButton,
    },
    /// The mouse wheel changed by the given signed steps.
    Wheel {
        /// Pointer position in window pixels.
        position: WindowPoint,
        /// Signed wheel steps.
        delta: i32,
    },
}

impl MouseEvent {
    pub(super) fn position(self) -> WindowPoint {
        match self {
            Self::Moved { position }
            | Self::ButtonDown { position, .. }
            | Self::ButtonUp { position, .. }
            | Self::Wheel { position, .. } => position,
        }
    }
}

/// Input payload delivered to the named WND input callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowInputEvent {
    /// Pointer moved over the window.
    MouseMove {
        /// Pointer position in window pixels.
        position: WindowPoint,
    },
    /// Pointer button pressed.
    MouseButtonDown {
        /// Pointer position in window pixels.
        position: WindowPoint,
        /// The button that was pressed.
        button: MouseButton,
    },
    /// Pointer button released.
    MouseButtonUp {
        /// Pointer position in window pixels.
        position: WindowPoint,
        /// The button that was released.
        button: MouseButton,
    },
    /// Mouse wheel movement.
    MouseWheel {
        /// Pointer position in window pixels.
        position: WindowPoint,
        /// Signed wheel steps.
        delta: i32,
    },
    /// Keyboard key and its platform-provided state byte.
    Key {
        /// Platform key code.
        key: u8,
        /// Platform-provided key state byte.
        state: u8,
    },
}

impl From<MouseEvent> for WindowInputEvent {
    fn from(event: MouseEvent) -> Self {
        match event {
            MouseEvent::Moved { position } => Self::MouseMove { position },
            MouseEvent::ButtonDown { position, button } => {
                Self::MouseButtonDown { position, button }
            }
            MouseEvent::ButtonUp { position, button } => Self::MouseButtonUp { position, button },
            MouseEvent::Wheel { position, delta } => Self::MouseWheel { position, delta },
        }
    }
}
