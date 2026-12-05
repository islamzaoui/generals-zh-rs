//! Native Winit-to-retained-UI input adaptation for the desktop launcher.

use game_client::{GameClientUi, GameClientUiDispatcher};
use sage_ui::{GameText, WindowDefinition, WindowStatus, WindowStyle};
use sage_vfs::VirtualFileSystem;
use winit::dpi::PhysicalSize;
use sage_ui::{
    GadgetKey, GadgetKeyState, LayoutCallbackPhase, MouseButton, MouseEvent, WindowCallbackDispatcher,
    WindowCallbackResult, WindowId, WindowInputEvent, WindowPoint, WindowSystemMessage,
    WindowManagerError,
};
use winit::{
    event::{ElementState, KeyEvent, MouseButton as WinitMouseButton, MouseScrollDelta, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};

/// Small callback target used while the launcher wires game-specific shell behavior.
#[derive(Debug, Default)]
pub struct UiShellCallbacks;

impl WindowCallbackDispatcher for UiShellCallbacks {
    fn system(
        &mut self,
        _window: WindowId,
        _callback: &str,
        message: WindowSystemMessage,
    ) -> WindowCallbackResult {
        match message {
            WindowSystemMessage::FocusChanged(true) => WindowCallbackResult::WantsFocus(true),
            _ => WindowCallbackResult::Handled,
        }
    }

    fn input(
        &mut self,
        _window: WindowId,
        _callback: &str,
        _event: WindowInputEvent,
    ) -> WindowCallbackResult {
        WindowCallbackResult::Handled
    }

    fn layout(&mut self, _layout: sage_ui::WindowLayoutId, callback: &str, phase: LayoutCallbackPhase) {
        tracing::debug!(callback, ?phase, "WND layout callback");
    }
}

impl GameClientUiDispatcher for UiShellCallbacks {
    fn gadget_message(&mut self, window: WindowId, message: sage_ui::GadgetMessage) {
        tracing::debug!(window = window.get(), ?message, "WND gadget notification");
    }
}

/// Accumulates high-resolution wheel deltas until a full row step is available.
///
/// Winit can report either line-based wheel steps or fractional pixel deltas.
/// Pixel input is normalized to 40 pixels per line and fractional movement is
/// retained between events so touchpads do not lose slow scrolling.
#[derive(Debug, Default)]
pub struct WheelAccumulator {
    remainder: f64,
}

impl WheelAccumulator {
    /// Adds a line-based wheel delta and returns whole signed scroll steps.
    #[must_use]
    pub fn push_lines(&mut self, lines: f64) -> i32 {
        self.push(lines)
    }

    /// Adds a pixel-based wheel delta and returns whole signed scroll steps.
    #[must_use]
    pub fn push_pixels(&mut self, pixels: f64) -> i32 {
        self.push(pixels / 40.0)
    }

    fn push(&mut self, delta: f64) -> i32 {
        if !delta.is_finite() {
            return 0;
        }
        let accumulated = self.remainder + delta;
        let integral = accumulated.trunc();
        let bounded = integral.clamp(f64::from(i32::MIN), f64::from(i32::MAX));
        #[allow(clippy::cast_possible_truncation)]
        let steps = bounded as i32;
        self.remainder = if integral == bounded {
            accumulated - integral
        } else {
            0.0
        };
        steps
    }
}

/// Converts physical Winit input into the retained window manager's event model.
#[derive(Debug, Default)]
pub struct UiEventAdapter {
    pointer: WindowPoint,
    wheel: WheelAccumulator,
    shift_held: bool,
}

impl UiEventAdapter {
    /// Routes one native window event to the focused or hit-tested retained gadget.
    ///
    /// # Errors
    ///
    /// Returns an error when a gadget transition refers to a window that is no
    /// longer owned by the UI manager, or a gadget rejects its state transition.
    pub fn route(
        &mut self,
        ui: &mut GameClientUi,
        callbacks: &mut UiShellCallbacks,
        event: &WindowEvent,
    ) -> Result<(), WindowManagerError> {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = WindowPoint::new(
                    physical_coordinate(position.x),
                    physical_coordinate(position.y),
                );
                ui.process_mouse(MouseEvent::Moved { position: self.pointer }, callbacks)?;
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer = WindowPoint::new(-1, -1);
                ui.process_mouse(MouseEvent::Moved { position: self.pointer }, callbacks)?;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(button) = translate_mouse_button(*button) {
                    let mouse_event = match state {
                        ElementState::Pressed => MouseEvent::ButtonDown {
                            position: self.pointer,
                            button,
                        },
                        ElementState::Released => MouseEvent::ButtonUp {
                            position: self.pointer,
                            button,
                        },
                    };
                    ui.process_mouse(mouse_event, callbacks)?;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let steps = match delta {
                    MouseScrollDelta::LineDelta(_, y) => self.wheel.push_lines(f64::from(*y)),
                    MouseScrollDelta::PixelDelta(position) => self.wheel.push_pixels(position.y),
                };
                if steps != 0 {
                    ui.process_mouse(
                        MouseEvent::Wheel {
                            position: self.pointer,
                            delta: steps,
                        },
                        callbacks,
                    )?;
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.shift_held = modifiers.state().shift_key();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                self.route_keyboard(ui, callbacks, event)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn route_keyboard(
        &self,
        ui: &mut GameClientUi,
        callbacks: &mut UiShellCallbacks,
        event: &KeyEvent,
    ) -> Result<(), WindowManagerError> {
        let key_state = match event.state {
            ElementState::Pressed => GadgetKeyState::Down,
            ElementState::Released => GadgetKeyState::Up,
        };
        if let Some(key) = translate_key(event.physical_key, self.shift_held) {
            ui.process_focused_gadget_key(key, key_state, callbacks)?;
            if key == GadgetKey::Activate && key_state == GadgetKeyState::Down {
                ui.commit_focused_text(callbacks)?;
            }
        }
        if key_state == GadgetKeyState::Down {
            if let Some(text) = event.text.as_deref() {
                for character in text.chars().filter(|character| !character.is_control()) {
                    ui.process_focused_text_character(character, callbacks)?;
                }
            }
        }
        Ok(())
    }
}

fn translate_mouse_button(button: WinitMouseButton) -> Option<MouseButton> {
    match button {
        WinitMouseButton::Left => Some(MouseButton::Left),
        WinitMouseButton::Right => Some(MouseButton::Right),
        WinitMouseButton::Middle => Some(MouseButton::Middle),
        _ => None,
    }
}

fn translate_key(key: PhysicalKey, shift_held: bool) -> Option<GadgetKey> {
    let PhysicalKey::Code(code) = key else {
        return None;
    };
    Some(match code {
        KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => GadgetKey::Activate,
        KeyCode::Tab if shift_held => GadgetKey::FocusPrevious,
        KeyCode::Tab => GadgetKey::FocusNext,
        KeyCode::Backspace => GadgetKey::Backspace,
        KeyCode::ArrowUp => GadgetKey::MoveUp,
        KeyCode::ArrowDown => GadgetKey::MoveDown,
        KeyCode::ArrowLeft => GadgetKey::MoveLeft,
        KeyCode::ArrowRight => GadgetKey::MoveRight,
        _ => return None,
    })
}

fn physical_coordinate(value: f64) -> i32 {
    if !value.is_finite() {
        return 0;
    }
    let rounded = value
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX));
    #[allow(clippy::cast_possible_truncation)]
    let coordinate = rounded as i32;
    coordinate
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_accumulator_preserves_fractional_pixel_motion_and_sign() {
        let mut wheel = WheelAccumulator::default();
        assert_eq!(wheel.push_pixels(15.0), 0);
        assert_eq!(wheel.push_pixels(15.0), 0);
        assert_eq!(wheel.push_pixels(15.0), 1);
        assert_eq!(wheel.push_lines(-2.0), -1);
        assert_eq!(wheel.push_lines(f64::NAN), 0);
    }

    #[test]
    fn native_mouse_buttons_and_keyboard_shortcuts_map_to_gadgets() {
        assert_eq!(translate_mouse_button(WinitMouseButton::Left), Some(MouseButton::Left));
        assert_eq!(translate_mouse_button(WinitMouseButton::Other(4)), None);
        assert_eq!(
            translate_key(PhysicalKey::Code(KeyCode::Tab), false),
            Some(GadgetKey::FocusNext)
        );
        assert_eq!(
            translate_key(PhysicalKey::Code(KeyCode::Tab), true),
            Some(GadgetKey::FocusPrevious)
        );
        assert_eq!(
            translate_key(PhysicalKey::Code(KeyCode::ArrowDown), false),
            Some(GadgetKey::MoveDown)
        );
        assert_eq!(
            translate_key(PhysicalKey::Code(KeyCode::Backspace), false),
            Some(GadgetKey::Backspace)
        );
    }

    #[test]
    fn physical_pointer_coordinates_are_finite_rounded_and_saturated() {
        assert_eq!(physical_coordinate(12.6), 13);
        assert_eq!(physical_coordinate(-2.4), -2);
        assert_eq!(physical_coordinate(f64::NAN), 0);
        assert_eq!(physical_coordinate(f64::INFINITY), 0);
        assert_eq!(physical_coordinate(f64::MAX), i32::MAX);
    }
}

/// Parses and loads the installed Main Menu layout, including its tab order.
pub fn load_main_menu_layout(
    vfs: &VirtualFileSystem,
    ui: &mut GameClientUi,
    callbacks: &mut UiShellCallbacks,
    size: PhysicalSize<u32>,
    game_text: &GameText,
) {
    if !ui.window_manager().roots().is_empty() {
        return;
    }
    let Some(path) = vfs.virtual_paths().find(|path| {
        path.to_ascii_lowercase().ends_with("mainmenu.wnd")
    }) else {
        tracing::warn!("No MainMenu.wnd was found in the mounted game assets");
        return;
    };
    let bytes = match vfs.read(path) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return,
        Err(failure) => {
            tracing::warn!(path, %failure, "Could not read MainMenu.wnd");
            return;
        }
    };
    let source = String::from_utf8_lossy(&bytes);
    let width = i32::try_from(size.width).unwrap_or(i32::MAX).max(1);
    let height = i32::try_from(size.height).unwrap_or(i32::MAX).max(1);
    let layout = match sage_ui::parse_layout(&source, width, height) {
        Ok(layout) => layout,
        Err(failure) => {
            tracing::warn!(path, %failure, "Could not parse MainMenu.wnd");
            return;
        }
    };
    let mut layout = layout;
    resolve_window_labels(&mut layout.windows, game_text);
    ui.load_layout(&layout, callbacks);
    let tab_order: Vec<_> = ui.window_manager().draw_order().into_iter().filter(|id| {
        ui.window_manager().window(*id).is_some_and(|window| {
            window.status().contains(WindowStatus::TABSTOP)
                || window.definition().style.contains(WindowStyle::TABSTOP)
        })
    }).collect();
    if let Err(failure) = ui.register_tab_order(&tab_order) {
        tracing::warn!(%failure, "Could not register Main Menu keyboard traversal order");
    } else if let Some(first) = tab_order.first() {
        if let Err(failure) = ui.set_focus(Some(*first), callbacks) {
            tracing::warn!(%failure, "Could not set initial Main Menu keyboard focus");
        }
    }
    tracing::info!(path, windows = ui.window_manager().draw_order().len(), "Loaded MainMenu.wnd into the retained UI runtime");
}


fn resolve_window_labels(windows: &mut [WindowDefinition], game_text: &GameText) {
    for window in windows {
        if let Some(text) = game_text.lookup(&window.text_label) {
            window.text_label = text.to_owned();
        }
        if let Some(text) = game_text.lookup(&window.tooltip_label) {
            window.tooltip_label = text.to_owned();
        }
        resolve_window_labels(&mut window.children, game_text);
    }
}
