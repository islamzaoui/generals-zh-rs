//! Game-client orchestration for retained WND layouts and typed gadget messages.
//!
//! Platform adapters translate native window events into the platform-neutral
//! MouseEvent and GadgetInput values in sage-ui. This layer owns the UI
//! manager and forwards callback/message traffic to the game shell.

use sage_ui::{
    GadgetInput, GadgetMessage, LayoutScript, MouseEvent, WindowCallbackDispatcher,
    WindowId, WindowLayoutId, WindowManager, WindowManagerError, WindowPoint,
    WindowStatus,
};

#[cfg(test)]
mod tests;

/// Receives typed gadget notifications in addition to the named WND callbacks.
pub trait GameClientUiDispatcher: WindowCallbackDispatcher {
    /// Delivers one engine-level gadget notification to the game shell.
    fn gadget_message(&mut self, _window: WindowId, _message: GadgetMessage) {}
}

/// Owns the retained WND runtime used by the game client.
///
/// The runtime keeps parser definitions, retained window lifetimes, input routing,
/// and typed gadget behavior together while leaving game-specific callback
/// implementations in the caller-provided dispatcher.
#[derive(Default)]
pub struct GameClientUi {
    windows: WindowManager,
}

impl GameClientUi {
    /// Creates an empty game-client UI runtime.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the retained window manager for read-only inspection.
    #[must_use]
    pub const fn window_manager(&self) -> &WindowManager {
        &self.windows
    }

    /// Returns mutable retained state for explicit shell-side configuration.
    pub fn window_manager_mut(&mut self) -> &mut WindowManager {
        &mut self.windows
    }

    /// Loads a parsed WND layout and dispatches its creation/init callbacks.
    pub fn load_layout<D: WindowCallbackDispatcher>(
        &mut self,
        layout: &LayoutScript,
        dispatcher: &mut D,
    ) -> WindowLayoutId {
        self.windows.load_layout(layout, dispatcher)
    }

    /// Unloads a layout and schedules its owned windows for deferred destruction.
    ///
    /// # Errors
    ///
    /// Returns UnknownLayout when the requested layout is not loaded.
    pub fn destroy_layout<D: WindowCallbackDispatcher>(
        &mut self,
        layout: WindowLayoutId,
        dispatcher: &mut D,
    ) -> Result<(), WindowManagerError> {
        self.windows.destroy_layout(layout, dispatcher)
    }

    /// Advances deferred destruction and each loaded layout's update callback.
    pub fn update<D: WindowCallbackDispatcher>(&mut self, dispatcher: &mut D) {
        self.windows.update(dispatcher);
    }

    /// Dispatches draw callbacks using the retained manager's WND z-order.
    pub fn draw<D: WindowCallbackDispatcher>(&self, dispatcher: &mut D) {
        self.windows.draw(dispatcher);
    }

    /// Routes one platform-neutral mouse event through the retained window tree.
    ///
    /// Hit-testing, modal restriction, capture, grabs, focus negotiation, and
    /// input bubbling remain owned by WindowManager.
    pub fn process_mouse<D: WindowCallbackDispatcher>(
        &mut self,
        event: MouseEvent,
        dispatcher: &mut D,
    ) -> bool {
        self.windows.process_mouse(event, dispatcher)
    }

    /// Routes a key/state pair to the currently focused WND input callback.
    pub fn process_key<D: WindowCallbackDispatcher>(
        &self,
        key: u8,
        state: u8,
        dispatcher: &mut D,
    ) -> bool {
        self.windows.process_key(key, state, dispatcher)
    }

    /// Runs one typed gadget input transition and forwards its messages to the shell.
    ///
    /// Focus traversal messages also invoke the retained manager's registered tab
    /// order. Tab selection updates child-pane visibility inside the manager before
    /// this method returns.
    ///
    /// # Errors
    ///
    /// Returns UnknownWindow for an ID not owned by the runtime, or a wrapped
    /// gadget error for an invalid control configuration/state operation.
    pub fn process_gadget_input<D: GameClientUiDispatcher>(
        &mut self,
        window: WindowId,
        input: GadgetInput,
        dispatcher: &mut D,
    ) -> Result<Vec<GadgetMessage>, WindowManagerError> {
        let messages = self.windows.process_gadget_input(window, input)?;
        for message in messages.iter().copied() {
            match message {
                GadgetMessage::FocusNext => {
                    self.windows.focus_next(false, dispatcher)?;
                }
                GadgetMessage::FocusPrevious => {
                    self.windows.focus_next(true, dispatcher)?;
                }
                _ => {}
            }
            dispatcher.gadget_message(window, message);
        }
        Ok(messages)
    }

    /// Returns the topmost enabled window at a screen-space pointer position.
    #[must_use]
    pub fn hit_test(&self, position: WindowPoint) -> Option<WindowId> {
        self.windows.hit_test(position, WindowStatus::empty(), WindowStatus::NOINPUT)
    }

    /// Registers the game-client's explicit keyboard traversal order.
    ///
    /// # Errors
    ///
    /// Returns UnknownWindow if any listed ID is not owned by this runtime.
    pub fn register_tab_order(
        &mut self,
        order: &[WindowId],
    ) -> Result<(), WindowManagerError> {
        self.windows.register_tab_order(order)
    }

    /// Requests keyboard focus using the retained manager's parent negotiation.
    ///
    /// # Errors
    ///
    /// Returns UnknownWindow when the target ID is not live.
    pub fn set_focus<D: WindowCallbackDispatcher>(
        &mut self,
        target: Option<WindowId>,
        dispatcher: &mut D,
    ) -> Result<bool, WindowManagerError> {
        self.windows.set_focus(target, dispatcher)
    }

    /// Configures one combo box through its typed gadget API.
    ///
    /// # Errors
    ///
    /// Returns UnknownWindow for an unknown window or a gadget error when the
    /// control type/configuration is invalid.
    pub fn set_combo_box_config(
        &mut self,
        window: WindowId,
        config: sage_ui::ComboBoxConfig,
    ) -> Result<(), WindowManagerError> {
        self.windows.set_combo_box_config(window, config)
    }

    /// Selects a tab and synchronizes retained child-pane visibility.
    ///
    /// # Errors
    ///
    /// Returns UnknownWindow for an unknown window or a gadget error for an
    /// invalid tab/control.
    pub fn select_tab(
        &mut self,
        window: WindowId,
        index: usize,
    ) -> Result<bool, WindowManagerError> {
        self.windows.select_tab(window, index)
    }
}
