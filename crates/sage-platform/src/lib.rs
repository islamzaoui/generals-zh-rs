//! Ported from: Core/GameEngineDevice/Source/Win32Device/Common/Win32GameEngine.cpp, Core/GameEngineDevice/Source/Win32Device/Common/Win32LocalFileSystem.cpp, Core/GameEngineDevice/Source/StdDevice/Common/StdLocalFileSystem.cpp, and Core/GameEngine/Source/GameClient/GUI/GameFont.cpp.
//! Cross-platform windowing, input, and OS filesystem layer (`Win32Device` replacement).

#![warn(missing_docs)]

mod cursor;
mod filesystem;
mod ime;
mod font;
mod keyboard;
mod mouse;
mod os_services;
mod window;

pub use cursor::{
    CURSOR_CAPTURE_DEFAULT, CURSOR_CAPTURE_IN_FULLSCREEN_GAME, CURSOR_CAPTURE_IN_FULLSCREEN_MENU,
    CURSOR_CAPTURE_IN_WINDOWED_GAME, CURSOR_CAPTURE_IN_WINDOWED_MENU, CursorCaptureBlockReason,
    CursorRuntime, PlatformCursor, set_cursor, set_cursor_icon, set_cursor_position,
    set_custom_cursor,
};
pub use filesystem::{DEFAULT_BUFFER_SIZE, PlatformFileInfo, PlatformFileSystem};
pub use font::PlatformFontRasterizer;
pub use ime::PlatformImeEvent;
pub use keyboard::{
    KEY_REPEAT_DELAY_MS, KEY_REPEAT_INTERVAL_MS, KeyTransition, KeyboardState, PlatformKey,
};
pub use os_services::{
    NativeOsServices, OSDBT_CANCEL, OSDBT_ERROR, OSDBT_OK, OsServices, WarningBoxResult,
    WarningButtons, WarningOtherFlags, busy_state_flags, display_warning_box,
    rts_flags_to_os_flags, set_busy_state,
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
    /// Moving the OS cursor to a position failed.
    #[error("cursor position failed: {0}")]
    CursorPosition(String),
    /// A platform filesystem operation failed.
    #[error("platform filesystem operation failed: {0}")]
    Io(#[from] std::io::Error),
    /// A font face name normalized to empty.
    #[error("font face name is empty")]
    FontFaceEmpty,
    /// Font bytes could not be parsed as a supported font.
    #[error("invalid font data for {face:?}: {reason}")]
    FontInvalid {
        /// Requested logical face name.
        face: String,
        /// Parser failure description.
        reason: String,
    },
    /// A font file could not be read.
    #[error("could not read font {path}: {source}")]
    FontRead {
        /// Path that was read.
        path: String,
        /// Underlying I/O failure.
        source: std::io::Error,
    },
    /// Rasterization was requested for an unregistered face.
    #[error("font face {0:?} is not registered")]
    FontNotRegistered(String),
    /// A glyph's raster bounds overflowed the bitmap allocation.
    #[error("glyph {0:?} is too large")]
    GlyphTooLarge(char),
}
