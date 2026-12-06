//! Ported from: Core/GameEngine/Include/GameClient/Mouse.h, Core/GameEngine/Source/GameClient/Input/Mouse.cpp, and Core/GameEngineDevice/Source/Win32Device/GameClient/Win32Mouse.cpp.
//! Cursor runtime: builtin/custom cursor selection, positioning, limits,
//! visibility, and the `CursorCaptureMode` gating from Mouse.h. The
//! capture decision itself is pure state (block-reason bits plus the
//! windowed/fullscreen × game/menu mode matrix); `apply` is the only part
//! that touches a real window.

use tracing::warn;
use winit::window::{CursorGrabMode, CursorIcon, CustomCursor, Window};

use crate::PlatformError;

/// `CursorCaptureMode_EnabledInWindowedGame` (Mouse.h): capture while in
/// game and windowed.
pub const CURSOR_CAPTURE_IN_WINDOWED_GAME: u32 = 1 << 0;
/// `CursorCaptureMode_EnabledInWindowedMenu` (Mouse.h).
pub const CURSOR_CAPTURE_IN_WINDOWED_MENU: u32 = 1 << 1;
/// `CursorCaptureMode_EnabledInFullscreenGame` (Mouse.h).
pub const CURSOR_CAPTURE_IN_FULLSCREEN_GAME: u32 = 1 << 2;
/// `CursorCaptureMode_EnabledInFullscreenMenu` (Mouse.h).
pub const CURSOR_CAPTURE_IN_FULLSCREEN_MENU: u32 = 1 << 3;
/// `CursorCaptureMode_Default` (Mouse.h): windowed game, fullscreen game,
/// and fullscreen menu — but not windowed menu.
pub const CURSOR_CAPTURE_DEFAULT: u32 = CURSOR_CAPTURE_IN_WINDOWED_GAME
    | CURSOR_CAPTURE_IN_FULLSCREEN_GAME
    | CURSOR_CAPTURE_IN_FULLSCREEN_MENU;

/// Reasons capture can be blocked (`CursorCaptureBlockReason`, Mouse.h),
/// each occupying one bit of the block-reason mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorCaptureBlockReason {
    /// Capture not initialized yet.
    NoInit,
    /// The game is paused.
    Paused,
    /// The window is unfocused.
    Unfocused,
    /// The cursor moved outside the game window.
    CursorOutside,
}

impl CursorCaptureBlockReason {
    const fn bit(self) -> u32 {
        match self {
            Self::NoInit => 1 << 0,
            Self::Paused => 1 << 1,
            Self::Unfocused => 1 << 2,
            Self::CursorOutside => 1 << 3,
        }
    }
}

/// A cursor to apply to a window: a builtin icon, a custom image cursor,
/// or none (hidden, upstream `SetCursor(nullptr)`).
#[derive(Debug, Clone)]
pub enum PlatformCursor {
    /// Builtin OS cursor icon.
    Builtin(CursorIcon),
    /// Custom RGBA cursor created through winit's event-loop API.
    Custom(CustomCursor),
    /// No cursor: the pointer is hidden.
    None,
}

/// Applies a builtin cursor icon to a window.
pub fn set_cursor_icon(window: &Window, icon: CursorIcon) {
    window.set_cursor(icon);
}

/// Applies a custom cursor to a window.
pub fn set_custom_cursor(window: &Window, cursor: CustomCursor) {
    window.set_cursor(cursor);
}

/// Applies any platform cursor selection to a window.
pub fn set_cursor(window: &Window, cursor: &PlatformCursor) {
    match cursor {
        PlatformCursor::Builtin(icon) => window.set_cursor(*icon),
        PlatformCursor::Custom(cursor) => window.set_cursor(cursor.clone()),
        PlatformCursor::None => window.set_cursor_visible(false),
    }
}

/// Moves the OS cursor to a logical position in the window.
///
/// # Errors
/// Returns an error when the platform refuses the move.
pub fn set_cursor_position(
    window: &Window,
    x: f64,
    y: f64,
) -> Result<(), PlatformError> {
    window
        .set_cursor_position(winit::dpi::LogicalPosition::new(x, y))
        .map_err(|error| PlatformError::CursorPosition(error.to_string()))
}

/// Cursor capture/visibility runtime state, mirroring upstream `Mouse`
/// (`m_cursorCaptureMode`, `m_captureBlockReasonBits`, `m_visible`,
/// `m_isCursorCaptured`, `m_minX..m_maxY`).
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct CursorRuntime {
    mode: u32,
    block_reasons: u32,
    visible: bool,
    captured: bool,
    windowed: bool,
    in_game: bool,
    limits: Option<(i32, i32, i32, i32)>,
}

impl Default for CursorRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl CursorRuntime {
    /// Creates a runtime with capture blocked by `NoInit` (as upstream's
    /// constructor does), the default capture mode, and a visible cursor.
    #[must_use]
    pub fn new() -> Self {
        Self {
            mode: CURSOR_CAPTURE_DEFAULT,
            block_reasons: CursorCaptureBlockReason::NoInit.bit(),
            visible: true,
            captured: false,
            windowed: true,
            in_game: false,
            limits: None,
        }
    }

    /// Unlocks capture (`initCapture`): clears the `NoInit` block reason.
    pub fn init_capture(&mut self) {
        self.block_reasons &= !CursorCaptureBlockReason::NoInit.bit();
    }

    /// Sets the capture mode bits and returns whether `can_capture`
    /// changed as a result (`setCursorCaptureMode` calls
    /// `refreshCursorCapture` only when the mode actually changes).
    pub fn set_cursor_capture_mode(&mut self, mode: u32) -> bool {
        if self.mode == mode {
            return false;
        }
        let before = self.can_capture();
        self.mode = mode;
        before != self.can_capture()
    }

    /// Returns the current capture mode bits.
    #[must_use]
    pub const fn cursor_capture_mode(&self) -> u32 {
        self.mode
    }

    /// Sets whether the window is currently windowed (vs fullscreen).
    pub fn set_windowed(&mut self, windowed: bool) {
        self.windowed = windowed;
    }

    /// Sets whether an interactive game (vs a menu) is showing; upstream
    /// reads this from `TheGameLogic->isInInteractiveGame()`.
    pub fn set_in_game(&mut self, in_game: bool) {
        self.in_game = in_game;
    }

    /// Blocks capture for `reason`; returns whether capture became
    /// impossible as a result.
    pub fn block_capture(&mut self, reason: CursorCaptureBlockReason) -> bool {
        let before = self.can_capture();
        self.block_reasons |= reason.bit();
        before && !self.can_capture()
    }

    /// Unblocks capture for `reason`; returns whether capture became
    /// possible as a result.
    pub fn unblock_capture(&mut self, reason: CursorCaptureBlockReason) -> bool {
        let before = self.can_capture();
        self.block_reasons &= !reason.bit();
        !before && self.can_capture()
    }

    /// Focus loss frees the cursor (`loseFocus`).
    pub fn lose_focus(&mut self) {
        self.block_capture(CursorCaptureBlockReason::Unfocused);
    }

    /// Focus regain recaptures (`regainFocus`).
    pub fn regain_focus(&mut self) {
        self.unblock_capture(CursorCaptureBlockReason::Unfocused);
    }

    /// Cursor moved outside the window (`onCursorMovedOutside`).
    pub fn on_cursor_moved_outside(&mut self) {
        self.block_capture(CursorCaptureBlockReason::CursorOutside);
    }

    /// Cursor moved back inside (`onCursorMovedInside`).
    pub fn on_cursor_moved_inside(&mut self) {
        self.unblock_capture(CursorCaptureBlockReason::CursorOutside);
    }

    /// Returns whether the cursor is currently inside (`isCursorInside`).
    #[must_use]
    pub const fn is_cursor_inside(&self) -> bool {
        self.block_reasons & CursorCaptureBlockReason::CursorOutside.bit() == 0
    }

    /// Returns whether capture is currently allowed (`canCapture`): no
    /// block reasons, and the mode bit for the current
    /// windowed/fullscreen × game/menu combination is set.
    #[must_use]
    pub const fn can_capture(&self) -> bool {
        if self.block_reasons != 0 {
            return false;
        }
        let bit = match (self.windowed, self.in_game) {
            (true, true) => CURSOR_CAPTURE_IN_WINDOWED_GAME,
            (true, false) => CURSOR_CAPTURE_IN_WINDOWED_MENU,
            (false, true) => CURSOR_CAPTURE_IN_FULLSCREEN_GAME,
            (false, false) => CURSOR_CAPTURE_IN_FULLSCREEN_MENU,
        };
        self.mode & bit != 0
    }

    /// Returns whether the cursor is currently captured
    /// (`isCursorCaptured`), as last applied to a window.
    #[must_use]
    pub const fn is_captured(&self) -> bool {
        self.captured
    }

    /// Sets cursor visibility (`setVisibility`); applied on the next
    /// `apply` call.
    pub fn set_visibility(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Returns the requested cursor visibility.
    #[must_use]
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Sets pointer limits (`setMouseLimits`): `min_x, min_y, max_x,
    /// max_y`, used to clamp `set_cursor_position` targets.
    pub fn set_limits(&mut self, min_x: i32, min_y: i32, max_x: i32, max_y: i32) {
        self.limits = Some((min_x, min_y, max_x, max_y));
    }

    /// Returns the current pointer limits, if set.
    #[must_use]
    pub const fn limits(&self) -> Option<(i32, i32, i32, i32)> {
        self.limits
    }

    /// Clamps a position to the configured limits, if any.
    #[must_use]
    pub fn clamped_position(&self, x: i32, y: i32) -> (i32, i32) {
        match self.limits {
            Some((min_x, min_y, max_x, max_y)) => (x.clamp(min_x, max_x), y.clamp(min_y, max_y)),
            None => (x, y),
        }
    }

    /// Applies the runtime state to a window: captures (confines) the
    /// cursor when `can_capture`, releases it otherwise, and sets
    /// visibility. Upstream `capture()` clips the cursor to the client
    /// rect (`ClipCursor`), which winit's `Confined` grab mirrors; a grab
    /// failure is logged, not fatal.
    pub fn apply(&mut self, window: &Window) {
        if self.can_capture() {
            if let Err(error) = window.set_cursor_grab(CursorGrabMode::Confined) {
                warn!(%error, "Could not capture the cursor");
                self.captured = false;
            } else {
                self.captured = true;
            }
        } else if self.captured {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            self.captured = false;
        }
        window.set_cursor_visible(self.visible);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unblocked(windowed: bool, in_game: bool) -> CursorRuntime {
        let mut runtime = CursorRuntime::new();
        runtime.init_capture();
        runtime.set_windowed(windowed);
        runtime.set_in_game(in_game);
        runtime
    }

    #[test]
    fn capture_is_blocked_until_initialized() {
        let mut runtime = CursorRuntime::new();
        assert!(!runtime.can_capture());
        runtime.set_cursor_capture_mode(u32::MAX);
        assert!(!runtime.can_capture(), "NoInit still blocks");
        runtime.init_capture();
        assert!(runtime.can_capture());
    }

    #[test]
    fn default_mode_captures_everywhere_except_windowed_menu() {
        assert!(unblocked(true, true).can_capture());
        assert!(!unblocked(true, false).can_capture());
        assert!(unblocked(false, true).can_capture());
        assert!(unblocked(false, false).can_capture());
    }

    #[test]
    fn mode_bits_gate_each_combination() {
        for (windowed, in_game, bit) in [
            (true, true, CURSOR_CAPTURE_IN_WINDOWED_GAME),
            (true, false, CURSOR_CAPTURE_IN_WINDOWED_MENU),
            (false, true, CURSOR_CAPTURE_IN_FULLSCREEN_GAME),
            (false, false, CURSOR_CAPTURE_IN_FULLSCREEN_MENU),
        ] {
            let mut runtime = unblocked(windowed, in_game);
            runtime.set_cursor_capture_mode(0);
            assert!(!runtime.can_capture(), "bit {bit:#x} cleared");
            assert!(runtime.set_cursor_capture_mode(bit));
            assert!(runtime.can_capture(), "bit {bit:#x} set");
            assert!(!runtime.set_cursor_capture_mode(bit), "unchanged mode");
        }
    }

    #[test]
    fn block_reasons_gate_capture_independently() {
        let mut runtime = unblocked(true, true);
        assert!(runtime.block_capture(CursorCaptureBlockReason::Paused));
        assert!(!runtime.can_capture());
        assert!(!runtime.block_capture(CursorCaptureBlockReason::Unfocused));
        assert!(!runtime.unblock_capture(CursorCaptureBlockReason::Paused));
        assert!(runtime.unblock_capture(CursorCaptureBlockReason::Unfocused));
        assert!(runtime.can_capture());
    }

    #[test]
    fn focus_and_outside_transitions_follow_upstream_names() {
        let mut runtime = unblocked(true, true);
        runtime.lose_focus();
        assert!(!runtime.can_capture());
        runtime.regain_focus();
        assert!(runtime.can_capture());

        runtime.on_cursor_moved_outside();
        assert!(!runtime.is_cursor_inside());
        assert!(!runtime.can_capture());
        runtime.on_cursor_moved_inside();
        assert!(runtime.is_cursor_inside());
        assert!(runtime.can_capture());
    }

    #[test]
    fn limits_clamp_positions_without_a_window() {
        let mut runtime = CursorRuntime::new();
        assert_eq!(runtime.clamped_position(-5, 500), (-5, 500));
        runtime.set_limits(0, 0, 100, 50);
        assert_eq!(runtime.limits(), Some((0, 0, 100, 50)));
        assert_eq!(runtime.clamped_position(150, -20), (100, 0));
        assert_eq!(runtime.clamped_position(40, 30), (40, 30));
    }

    #[test]
    fn visibility_defaults_visible_and_can_be_toggled() {
        let mut runtime = CursorRuntime::new();
        assert!(runtime.is_visible());
        runtime.set_visibility(false);
        assert!(!runtime.is_visible());
    }
}
