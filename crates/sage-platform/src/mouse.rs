//! Ported from: Core/GameEngine/Include/GameClient/Mouse.h and Core/GameEngine/Source/GameClient/Input/Mouse.cpp.
//! Pure mouse state machine: position (clamped to mouse limits), buttons,
//! wheel accumulation in 120-unit notches, drag detection, and synthesized
//! double-click from the upstream `CLICK_SENSITIVITY` /
//! `CLICK_DISTANCE_DELTA` constants. Upstream gets double-clicks from OS
//! `WM_*DBLCLK` messages; winit reports plain presses, so the second press
//! is synthesized here from the same constants Mouse.h defines.

// The default drag tolerance is semantic (CLICK_DISTANCE_DELTA), not zero,
// so `Default` is hand-written rather than derived.
#![allow(clippy::derivable_impls)]

use std::collections::BTreeMap;

use winit::event::MouseButton as WinitMouseButton;

/// Double-click sensitivity in frames (`CLICK_SENSITIVITY`), at the
/// engine's 30 FPS logic rate.
pub const CLICK_SENSITIVITY_FRAMES: u64 = 15;
/// Double-click distance tolerance in pixels (`CLICK_DISTANCE_DELTA`).
pub const CLICK_DISTANCE_DELTA_PX: i32 = 10;
/// Squared double-click distance tolerance
/// (`CLICK_DISTANCE_DELTA_SQUARED`).
pub const CLICK_DISTANCE_DELTA_SQUARED: i64 = 100;
/// Wheel units per notch (`MOUSE_WHEEL_DELTA`).
pub const MOUSE_WHEEL_DELTA: i32 = 120;
/// Default click time tolerance in milliseconds: `CLICK_SENSITIVITY`
/// frames at 30 FPS (15 * 33.333...), used by `is_click`.
pub const CLICK_TIME_TOLERANCE_MS: u64 = 500;

/// Platform mouse button identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlatformMouseButton {
    /// Left button.
    Left,
    /// Right button.
    Right,
    /// Middle button.
    Middle,
    /// Any other button, by the host's button code.
    Other(u16),
}

impl PlatformMouseButton {
    /// Maps a winit mouse button onto a platform button.
    #[must_use]
    pub const fn from_winit(button: WinitMouseButton) -> Self {
        match button {
            WinitMouseButton::Left => Self::Left,
            WinitMouseButton::Right => Self::Right,
            WinitMouseButton::Middle => Self::Middle,
            WinitMouseButton::Back => Self::Other(3),
            WinitMouseButton::Forward => Self::Other(4),
            WinitMouseButton::Other(code) => Self::Other(code),
        }
    }
}

/// Button event outcome from `MouseState::button_down` / `button_up`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButtonTransition {
    /// The button went down.
    Pressed,
    /// The button went down as the second press of a double-click.
    DoubleClick,
    /// The button went up.
    Released,
    /// Nothing changed (release of an already-up button).
    Ignored,
}

#[derive(Debug, Clone, Copy)]
struct ButtonRecord {
    down: bool,
    press_pos: (i32, i32),
    last_down_pos: (i32, i32),
    last_down_frame: u64,
    has_last_down: bool,
}

impl Default for ButtonRecord {
    fn default() -> Self {
        Self {
            down: false,
            press_pos: (0, 0),
            last_down_pos: (0, 0),
            last_down_frame: 0,
            has_last_down: false,
        }
    }
}

/// Platform mouse state, mirroring upstream `MouseIO` accumulation:
/// current position clamped by `moveMouse` to `m_minX..m_maxX` /
/// `m_minY..m_maxY`, per-button down/up state, and a wheel accumulator in
/// `MOUSE_WHEEL_DELTA` units.
#[derive(Debug)]
pub struct MouseState {
    position: (i32, i32),
    previous_position: (i32, i32),
    limits: Option<(i32, i32, i32, i32)>,
    buttons: BTreeMap<PlatformMouseButton, ButtonRecord>,
    wheel: i32,
    drag_tolerance_px: i32,
}

impl Default for MouseState {
    fn default() -> Self {
        Self::new()
    }
}

impl MouseState {
    /// Creates a mouse state at the origin with no limits and the default
    /// drag/double-click tolerance from `CLICK_DISTANCE_DELTA`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            position: (0, 0),
            previous_position: (0, 0),
            limits: None,
            buttons: BTreeMap::new(),
            wheel: 0,
            drag_tolerance_px: CLICK_DISTANCE_DELTA_PX,
        }
    }

    /// Sets the movement limits (`setMouseLimits`): `min_x, min_y, max_x,
    /// max_y`. The current position is clamped immediately.
    pub fn set_limits(&mut self, min_x: i32, min_y: i32, max_x: i32, max_y: i32) {
        self.limits = Some((min_x, min_y, max_x, max_y));
        self.position = self.clamped(self.position);
    }

    /// Clears any movement limits.
    pub fn clear_limits(&mut self) {
        self.limits = None;
    }

    /// Returns the current mouse limits, if set.
    #[must_use]
    pub const fn limits(&self) -> Option<(i32, i32, i32, i32)> {
        self.limits
    }

    /// Sets the drag tolerance in pixels (upstream `m_dragTolerance` from
    /// Mouse.ini `DragTolerance`); also the double-click distance budget.
    pub fn set_drag_tolerance_px(&mut self, px: i32) {
        self.drag_tolerance_px = px.max(0);
    }

    fn clamped(&self, pos: (i32, i32)) -> (i32, i32) {
        match self.limits {
            Some((min_x, min_y, max_x, max_y)) => {
                (pos.0.clamp(min_x, max_x), pos.1.clamp(min_y, max_y))
            }
            None => pos,
        }
    }

    /// Current (clamped) pointer position.
    #[must_use]
    pub const fn position(&self) -> (i32, i32) {
        self.position
    }

    /// Movement since the previous `move_to` call.
    #[must_use]
    pub const fn delta(&self) -> (i32, i32) {
        (
            self.position.0 - self.previous_position.0,
            self.position.1 - self.previous_position.1,
        )
    }

    /// Moves the pointer to an absolute position (clamped to the limits)
    /// and returns the new position.
    pub fn move_to(&mut self, x: i32, y: i32) -> (i32, i32) {
        self.previous_position = self.position;
        self.position = self.clamped((x, y));
        self.position
    }

    /// Moves the pointer by a relative delta (clamped to the limits) and
    /// returns the new position.
    pub fn move_by(&mut self, dx: i32, dy: i32) -> (i32, i32) {
        self.move_to(
            self.position.0.saturating_add(dx),
            self.position.1.saturating_add(dy),
        )
    }

    /// Feeds a button press at logic `frame` and returns the transition.
    ///
    /// A press is a `DoubleClick` when the previous press of the same
    /// button happened within `CLICK_SENSITIVITY_FRAMES` frames and
    /// `CLICK_DISTANCE_DELTA_PX` pixels (squared-distance comparison, as
    /// upstream `isClick`).
    pub fn button_down(
        &mut self,
        button: PlatformMouseButton,
        x: i32,
        y: i32,
        frame: u64,
    ) -> MouseButtonTransition {
        self.move_to(x, y);
        let record = self.buttons.entry(button).or_default();
        let is_double = record.has_last_down
            && frame.saturating_sub(record.last_down_frame) <= CLICK_SENSITIVITY_FRAMES
            && distance_squared(record.last_down_pos, (x, y)) <= squared_i64(self.drag_tolerance_px);
        record.down = true;
        record.press_pos = (x, y);
        record.last_down_pos = (x, y);
        record.last_down_frame = frame;
        record.has_last_down = true;
        if is_double {
            MouseButtonTransition::DoubleClick
        } else {
            MouseButtonTransition::Pressed
        }
    }

    /// Feeds a button release at logic `frame`.
    pub fn button_up(
        &mut self,
        button: PlatformMouseButton,
        x: i32,
        y: i32,
        #[allow(unused_variables)] frame: u64,
    ) -> MouseButtonTransition {
        self.move_to(x, y);
        let record = self.buttons.entry(button).or_default();
        if record.down {
            record.down = false;
            MouseButtonTransition::Released
        } else {
            MouseButtonTransition::Ignored
        }
    }

    /// Returns whether a button is currently down.
    #[must_use]
    pub fn is_down(&self, button: PlatformMouseButton) -> bool {
        self.buttons.get(&button).is_some_and(|r| r.down)
    }

    /// Returns whether a button is being dragged: held down and moved
    /// further than the drag tolerance from its press point (upstream
    /// `checkForDrag`, which turns a held button's later frames into drag
    /// events).
    #[must_use]
    pub fn is_dragging(&self, button: PlatformMouseButton) -> bool {
        self.buttons.get(&button).is_some_and(|record| {
            record.down
                && distance_squared(record.press_pos, self.position)
                    > squared_i64(self.drag_tolerance_px)
        })
    }

    /// Adds raw wheel units (multiples of `MOUSE_WHEEL_DELTA` per notch,
    /// as upstream device events carry them).
    pub fn add_wheel_units(&mut self, units: i32) {
        self.wheel = self.wheel.saturating_add(units);
    }

    /// Adds fractional wheel lines (positive is up/away), converting at
    /// `MOUSE_WHEEL_DELTA` units per line and truncating toward zero, the
    /// way upstream accumulates integer wheel positions.
    pub fn add_wheel_lines(&mut self, lines: f64) {
        if !lines.is_finite() {
            return;
        }
        #[allow(clippy::cast_possible_truncation)]
        let units = (lines * f64::from(MOUSE_WHEEL_DELTA)) as i32;
        self.add_wheel_units(units);
    }

    /// Returns the accumulated wheel units and resets the accumulator
    /// (upstream clears `wheelPos` each frame in `processMouseEvent`).
    pub fn take_wheel(&mut self) -> i32 {
        let wheel = self.wheel;
        self.wheel = 0;
        wheel
    }

    /// Upstream `Mouse::isClick` (2D form): true when the elapsed time and
    /// anchor distance are both within the given tolerances. Defaults for
    /// the tolerances are `CLICK_TIME_TOLERANCE_MS` and
    /// `CLICK_DISTANCE_DELTA_PX`.
    #[must_use]
    pub fn is_click(
        time0_ms: u64,
        time1_ms: u64,
        anchor0: (i32, i32),
        anchor1: (i32, i32),
        max_ms: u64,
        max_px: i32,
    ) -> bool {
        time1_ms.saturating_sub(time0_ms) <= max_ms
            && distance_squared(anchor0, anchor1) <= squared_i64(max_px)
    }

    /// Resets button and wheel state (focus loss). Position and limits
    /// are kept.
    pub fn reset(&mut self) {
        self.buttons.clear();
        self.wheel = 0;
        self.previous_position = self.position;
    }
}

fn distance_squared(a: (i32, i32), b: (i32, i32)) -> i64 {
    let dx = i64::from(a.0) - i64::from(b.0);
    let dy = i64::from(a.1) - i64::from(b.1);
    dx * dx + dy * dy
}

fn squared_i64(v: i32) -> i64 {
    i64::from(v) * i64::from(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_is_clamped_to_limits() {
        let mut mouse = MouseState::new();
        mouse.set_limits(0, 0, 100, 50);
        assert_eq!(mouse.move_to(150, -20), (100, 0));
        assert_eq!(mouse.position(), (100, 0));
        assert_eq!(mouse.delta(), (100, 0));
        assert_eq!(mouse.move_by(-30, 10), (70, 10));
        mouse.clear_limits();
        assert_eq!(mouse.move_to(500, 500), (500, 500));
    }

    #[test]
    fn second_press_within_sensitivity_is_a_double_click() {
        let mut mouse = MouseState::new();
        assert_eq!(
            mouse.button_down(PlatformMouseButton::Left, 100, 100, 10),
            MouseButtonTransition::Pressed
        );
        assert_eq!(
            mouse.button_up(PlatformMouseButton::Left, 100, 100, 12),
            MouseButtonTransition::Released
        );
        // 15-10 = 5 frames later, 4 px away: double-click.
        assert_eq!(
            mouse.button_down(PlatformMouseButton::Left, 104, 100, 15),
            MouseButtonTransition::DoubleClick
        );
        mouse.button_up(PlatformMouseButton::Left, 104, 100, 16);
        // 20 frames after the last press: too late.
        assert_eq!(
            mouse.button_down(PlatformMouseButton::Left, 104, 100, 35),
            MouseButtonTransition::Pressed
        );
        mouse.button_up(PlatformMouseButton::Left, 104, 100, 36);
        // Within frames but 30 px away: too far.
        assert_eq!(
            mouse.button_down(PlatformMouseButton::Left, 134, 100, 40),
            MouseButtonTransition::Pressed
        );
        // Other buttons are independent.
        assert_eq!(
            mouse.button_down(PlatformMouseButton::Right, 134, 100, 41),
            MouseButtonTransition::Pressed
        );
    }

    #[test]
    fn drag_starts_beyond_tolerance_from_press_point() {
        let mut mouse = MouseState::new();
        mouse.button_down(PlatformMouseButton::Left, 50, 50, 1);
        assert!(!mouse.is_dragging(PlatformMouseButton::Left));
        mouse.move_to(58, 50);
        assert!(!mouse.is_dragging(PlatformMouseButton::Left));
        mouse.move_to(61, 50);
        assert!(mouse.is_dragging(PlatformMouseButton::Left));
        mouse.button_up(PlatformMouseButton::Left, 61, 50, 3);
        assert!(!mouse.is_dragging(PlatformMouseButton::Left));
        // A tighter configured tolerance starts the drag earlier.
        mouse.set_drag_tolerance_px(2);
        mouse.button_down(PlatformMouseButton::Left, 0, 0, 4);
        mouse.move_to(3, 0);
        assert!(mouse.is_dragging(PlatformMouseButton::Left));
    }

    #[test]
    fn wheel_accumulates_in_120_unit_notches() {
        let mut mouse = MouseState::new();
        mouse.add_wheel_units(MOUSE_WHEEL_DELTA);
        mouse.add_wheel_lines(1.5);
        mouse.add_wheel_lines(-0.5);
        assert_eq!(mouse.take_wheel(), 120 + 180 - 60);
        assert_eq!(mouse.take_wheel(), 0, "take clears the accumulator");
    }

    #[test]
    fn is_click_applies_time_and_distance_tolerances() {
        assert!(MouseState::is_click(100, 400, (10, 10), (15, 10), 500, 10));
        assert!(!MouseState::is_click(100, 601, (10, 10), (10, 10), 500, 10));
        assert!(!MouseState::is_click(100, 200, (10, 10), (21, 10), 500, 10));
        assert_eq!(CLICK_DISTANCE_DELTA_SQUARED, 100);
        assert_eq!(CLICK_TIME_TOLERANCE_MS, 500);
    }

    #[test]
    fn reset_clears_buttons_and_wheel() {
        let mut mouse = MouseState::new();
        mouse.button_down(PlatformMouseButton::Left, 5, 5, 1);
        mouse.add_wheel_units(120);
        mouse.reset();
        assert!(!mouse.is_down(PlatformMouseButton::Left));
        assert_eq!(mouse.take_wheel(), 0);
        assert_eq!(
            mouse.button_up(PlatformMouseButton::Left, 5, 5, 2),
            MouseButtonTransition::Ignored
        );
    }

    #[test]
    fn winit_buttons_map_to_platform_buttons() {
        assert_eq!(
            PlatformMouseButton::from_winit(WinitMouseButton::Left),
            PlatformMouseButton::Left
        );
        assert_eq!(
            PlatformMouseButton::from_winit(WinitMouseButton::Back),
            PlatformMouseButton::Other(3)
        );
    }
}
