//! Native Winit-to-retained-UI input adaptation for the desktop launcher.

use std::collections::{BTreeMap, VecDeque};

mod menus;
pub use menus::{apply_main_menu_commands, load_main_menu_layout};

use game_client::{GameClientUi, GameClientUiDispatcher};
use sage_platform::{KeyboardState, MouseState, PlatformKey, PlatformMouseButton};
use sage_ui::GadgetMessage;
use sage_ui::{
    GadgetKey, GadgetKeyState, LayoutCallbackPhase, MouseButton, MouseEvent,
    WindowCallbackDispatcher, WindowCallbackResult, WindowId, WindowInputEvent, WindowManagerError,
    WindowPoint, WindowSystemMessage,
};
use winit::{
    event::{
        ElementState, KeyEvent, MouseButton as WinitMouseButton, MouseScrollDelta, WindowEvent,
    },
    keyboard::{KeyCode, PhysicalKey},
};

/// Main Menu actions supported by the Phase 3 shell vertical slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainMenuCommand {
    /// Return to the main set of menu buttons.
    ShowMain,
    /// Show the single-player dropdown.
    ShowSinglePlayer,
    /// Show the multiplayer dropdown with distinct Online and Network choices.
    ShowMultiplayer,
    /// Show the replay dropdown.
    ShowReplay,
    /// Online selected; the Steam workflow belongs to a later networking phase.
    SelectOnline,
    /// Network selected; the LAN transport is outside the Phase 3 UI slice.
    SelectNetwork,
    /// Open the single-player skirmish setup layout.
    SelectSkirmish,
    /// Open the replay browser layout.
    SelectReplay,
    /// Open the saved-game browser layout.
    SelectLoadGame,
    /// Open the credits layout.
    SelectCredits,
    /// Open the options layout when the asset exists.
    OpenOptions,
    /// Start the training faction-hover transition.
    HoverTraining,
    /// Reverse the training faction-hover transition.
    LeaveTraining,
    /// Start the skirmish faction-hover transition.
    HoverSkirmish,
    /// Reverse the skirmish faction-hover transition.
    LeaveSkirmish,
    /// Start the USA faction-hover transition.
    HoverUsa,
    /// Reverse the USA faction-hover transition.
    LeaveUsa,
    /// Start the GLA faction-hover transition.
    HoverGla,
    /// Reverse the GLA faction-hover transition.
    LeaveGla,
    /// Start the China faction-hover transition.
    HoverChina,
    /// Reverse the China faction-hover transition.
    LeaveChina,
    /// Exit the application.
    Quit,
}

/// Resolves retained control identities into Main Menu actions.
#[derive(Debug, Default)]
pub struct UiShellCallbacks {
    window_names: BTreeMap<WindowId, String>,
    commands: VecDeque<MainMenuCommand>,
    quit_requested: bool,
    main_menu_root: Option<WindowId>,
    pushed_layouts: Vec<sage_ui::WindowLayoutId>,
    tooltip_callbacks: BTreeMap<String, String>,
}

impl UiShellCallbacks {
    /// Registers the authored WND name for a retained control.
    pub fn bind_window(&mut self, window: WindowId, name: impl Into<String>) {
        self.window_names.insert(window, name.into());
    }

    /// Drains queued Main Menu actions produced by input dispatch.
    pub fn take_commands(&mut self) -> Vec<MainMenuCommand> {
        self.commands.drain(..).collect()
    }

    /// Returns whether the Exit control has been selected.
    #[must_use]
    pub const fn quit_requested(&self) -> bool {
        self.quit_requested
    }

    /// Registers the display text returned by a named WND TOOLTIPCALLBACK.
    ///
    /// The callback key is matched case-insensitively; an empty value suppresses the tooltip.
    #[allow(dead_code)]
    pub fn register_tooltip_callback(
        &mut self,
        callback: impl Into<String>,
        display_text: impl Into<String>,
    ) {
        self.tooltip_callbacks
            .insert(callback.into().to_ascii_lowercase(), display_text.into());
    }

    fn enqueue_hover_transition(&mut self, window: WindowId, message: WindowSystemMessage) {
        let transition = match message {
            WindowSystemMessage::MouseEntered => true,
            WindowSystemMessage::MouseLeft => false,
            _ => return,
        };
        let Some(name) = self.window_names.get(&window) else {
            return;
        };
        let Some(control) = name.rsplit(':').next() else {
            return;
        };
        let command = match (control, transition) {
            ("ButtonChallenge" | "ButtonTraining", true) => MainMenuCommand::HoverTraining,
            ("ButtonChallenge" | "ButtonTraining", false) => MainMenuCommand::LeaveTraining,
            ("ButtonSkirmish", true) => MainMenuCommand::HoverSkirmish,
            ("ButtonSkirmish", false) => MainMenuCommand::LeaveSkirmish,
            ("ButtonUSA" | "ButtonUsa", true) => MainMenuCommand::HoverUsa,
            ("ButtonUSA" | "ButtonUsa", false) => MainMenuCommand::LeaveUsa,
            ("ButtonGLA" | "ButtonGla", true) => MainMenuCommand::HoverGla,
            ("ButtonGLA" | "ButtonGla", false) => MainMenuCommand::LeaveGla,
            ("ButtonChina", true) => MainMenuCommand::HoverChina,
            ("ButtonChina", false) => MainMenuCommand::LeaveChina,
            _ => return,
        };
        self.commands.push_back(command);
    }

    fn enqueue_for_window(&mut self, window: WindowId, message: GadgetMessage) {
        if message != GadgetMessage::Selected {
            return;
        }
        let Some(name) = self.window_names.get(&window) else {
            return;
        };
        let Some(control) = name.rsplit(':').next() else {
            return;
        };
        let command = match control {
            "ButtonSinglePlayer" => MainMenuCommand::ShowSinglePlayer,
            "ButtonMultiplayer" => MainMenuCommand::ShowMultiplayer,
            "ButtonSingleBack"
            | "ButtonMultiBack"
            | "ButtonLoadReplayBack"
            | "ButtonBack"
            | "ButtonCancel" => MainMenuCommand::ShowMain,
            "ButtonLoadReplay" => MainMenuCommand::ShowReplay,
            "ButtonSkirmish" => MainMenuCommand::SelectSkirmish,
            "ButtonReplay" => MainMenuCommand::SelectReplay,
            "ButtonLoadGame" => MainMenuCommand::SelectLoadGame,
            "ButtonCredits" => MainMenuCommand::SelectCredits,
            "ButtonOptions" => MainMenuCommand::OpenOptions,
            "ButtonOnline" => MainMenuCommand::SelectOnline,
            "ButtonNetwork" => MainMenuCommand::SelectNetwork,
            "ButtonExit" => MainMenuCommand::Quit,
            _ => return,
        };
        self.quit_requested |= command == MainMenuCommand::Quit;
        self.commands.push_back(command);
    }
}

impl WindowCallbackDispatcher for UiShellCallbacks {
    fn system(
        &mut self,
        window: WindowId,
        _callback: &str,
        message: WindowSystemMessage,
    ) -> WindowCallbackResult {
        self.enqueue_hover_transition(window, message);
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

    fn tooltip(&mut self, _window: WindowId, callback: &str, label: &str) -> Option<String> {
        self.tooltip_callbacks
            .get(&callback.to_ascii_lowercase())
            .cloned()
            .or_else(|| (!label.is_empty()).then(|| label.to_owned()))
    }

    fn layout(
        &mut self,
        _layout: sage_ui::WindowLayoutId,
        callback: &str,
        phase: LayoutCallbackPhase,
    ) {
        tracing::debug!(callback, ?phase, "WND layout callback");
    }
}

impl GameClientUiDispatcher for UiShellCallbacks {
    fn gadget_message(&mut self, window: WindowId, message: GadgetMessage) {
        tracing::debug!(window = window.get(), ?message, "WND gadget notification");
        self.enqueue_for_window(window, message);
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
        self.remainder = if integral >= f64::from(i32::MIN) && integral <= f64::from(i32::MAX) {
            accumulated - integral
        } else {
            0.0
        };
        steps
    }
}

fn wall_clock_ms() -> u64 {
    u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis()),
    )
    .unwrap_or(0)
}

/// Converts physical Winit input into the retained window manager's event model.
///
/// Physical key/button state is mirrored into the platform keyboard and
/// mouse state machines (modifiers/caps lock, double-click synthesis,
/// limits); routing to the retained UI stays as before, driven by the
/// translated events below.
#[derive(Debug, Default)]
pub struct UiEventAdapter {
    pointer: WindowPoint,
    wheel: WheelAccumulator,
    keyboard: KeyboardState,
    mouse: MouseState,
    input_frame: u64,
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
        self.input_frame += 1;
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = self.mouse.move_to(
                    physical_coordinate(position.x),
                    physical_coordinate(position.y),
                );
                self.pointer = WindowPoint::new(x, y);
                ui.process_mouse(
                    MouseEvent::Moved {
                        position: self.pointer,
                    },
                    callbacks,
                )?;
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer = WindowPoint::new(-1, -1);
                ui.process_mouse(
                    MouseEvent::Moved {
                        position: self.pointer,
                    },
                    callbacks,
                )?;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let platform_button = PlatformMouseButton::from_winit(*button);
                match state {
                    ElementState::Pressed => {
                        self.mouse.button_down(
                            platform_button,
                            self.pointer.x,
                            self.pointer.y,
                            self.input_frame,
                        );
                    }
                    ElementState::Released => {
                        self.mouse.button_up(
                            platform_button,
                            self.pointer.x,
                            self.pointer.y,
                            self.input_frame,
                        );
                    }
                }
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
                match delta {
                    MouseScrollDelta::LineDelta(_, y) => {
                        self.mouse.add_wheel_lines(f64::from(*y));
                    }
                    MouseScrollDelta::PixelDelta(position) => {
                        self.mouse.add_wheel_lines(position.y / 40.0);
                    }
                }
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
                self.keyboard.apply_winit_modifiers(modifiers);
            }
            WindowEvent::Focused(false) => {
                // Focus loss drops stuck keys (upstream resetKeys on
                // KEY_LOST) so a modifier released while unfocused cannot
                // stay held in the launcher.
                self.keyboard.reset_keys();
                self.mouse.reset();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                self.route_keyboard(ui, callbacks, event)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn route_keyboard(
        &mut self,
        ui: &mut GameClientUi,
        callbacks: &mut UiShellCallbacks,
        event: &KeyEvent,
    ) -> Result<(), WindowManagerError> {
        let key_state = match event.state {
            ElementState::Pressed => GadgetKeyState::Down,
            ElementState::Released => GadgetKeyState::Up,
        };
        if let Some(platform_key) = PlatformKey::from_winit_physical(event.physical_key) {
            self.keyboard.key_event(
                platform_key,
                event.state == ElementState::Pressed,
                wall_clock_ms(),
                event.repeat,
            );
        }
        if let Some(key) = translate_key(event.physical_key, self.keyboard.is_shift()) {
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
#[path = "ui_input_tests.rs"]
mod tests;
