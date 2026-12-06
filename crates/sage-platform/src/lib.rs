//! Cross-platform windowing, input, and OS filesystem layer (`Win32Device` replacement).

#![warn(missing_docs)]

mod filesystem;
mod font;
mod keyboard;
mod mouse;
mod window;

pub use filesystem::{DEFAULT_BUFFER_SIZE, PlatformFileInfo, PlatformFileSystem};
pub use font::PlatformFontRasterizer;
pub use keyboard::{
    KEY_REPEAT_DELAY_MS, KEY_REPEAT_INTERVAL_MS, KeyTransition, KeyboardState, PlatformKey,
};
pub use mouse::{
    CLICK_DISTANCE_DELTA_PX, CLICK_DISTANCE_DELTA_SQUARED, CLICK_SENSITIVITY_FRAMES,
    CLICK_TIME_TOLERANCE_MS, MOUSE_WHEEL_DELTA, MouseButtonTransition, MouseState,
    PlatformMouseButton,
};
pub use window::{PlatformEventHandler, WindowConfig, WindowRuntime};

/// Platform errors.
#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    /// Window creation failed.
    #[error("window creation failed: {0}")]
    WindowInit(String),
    /// A zero-duration frame interval is not valid for event-loop pacing.
    #[error("window frame interval must be greater than zero")]
    InvalidFrameInterval,
    /// Initial logical dimensions must be finite and greater than zero.
    #[error("window width and height must be finite positive values")]
    InvalidWindowSize,
    /// Event-loop initialization or execution failed.
    #[error("window event loop failed: {0}")]
    EventLoop(#[from] winit::error::EventLoopError),
    /// Cursor capture failed.
    #[error("cursor capture failed: {0}")]
    CursorCapture(String),
    /// A platform filesystem operation failed.
    #[error("platform filesystem operation failed: {0}")]
    Io(#[from] std::io::Error),
}
