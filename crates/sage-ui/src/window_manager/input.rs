//! Focus, modal ownership, hit-testing, and input routing for the retained window tree.

use super::*;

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
    Moved { position: WindowPoint },
    /// A button was pressed.
    ButtonDown { position: WindowPoint, button: MouseButton },
    /// A button was released.
    ButtonUp { position: WindowPoint, button: MouseButton },
    /// The mouse wheel changed by the given signed steps.
    Wheel { position: WindowPoint, delta: i32 },
}

impl MouseEvent {
    fn position(self) -> WindowPoint {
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
    MouseMove { position: WindowPoint },
    /// Pointer button pressed.
    MouseButtonDown { position: WindowPoint, button: MouseButton },
    /// Pointer button released.
    MouseButtonUp { position: WindowPoint, button: MouseButton },
    /// Mouse wheel movement.
    MouseWheel { position: WindowPoint, delta: i32 },
    /// Keyboard key and its platform-provided state byte.
    Key { key: u8, state: u8 },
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

impl WindowManager {
    /// Returns the current keyboard-focus window.
    #[must_use]
    pub const fn keyboard_focus(&self) -> Option<WindowId> {
        self.keyboard_focus
    }

    /// Returns the current mouse-capture window.
    #[must_use]
    pub const fn mouse_capture(&self) -> Option<WindowId> {
        self.mouse_capture
    }

    /// Returns the most recently registered modal root window.
    #[must_use]
    pub fn modal_window(&self) -> Option<WindowId> {
        self.modal_stack.first().copied()
    }

    /// Adds a root window to the top of the modal stack.
    ///
    /// Registering an already-modal window moves it to the top without
    /// creating a duplicate entry.
    pub fn set_modal(&mut self, id: WindowId) -> Result<(), WindowManagerError> {
        let window = self.windows.get(&id).ok_or(WindowManagerError::UnknownWindow(id))?;
        if window.parent.is_some() {
            return Err(WindowManagerError::ModalWindowMustBeRoot(id));
        }
        self.modal_stack.retain(|entry| *entry != id);
        self.modal_stack.insert(0, id);
        Ok(())
    }

    /// Removes a window from the modal stack; returns false if it was not modal.
    pub fn unset_modal(&mut self, id: WindowId) -> Result<bool, WindowManagerError> {
        if !self.windows.contains_key(&id) {
            return Err(WindowManagerError::UnknownWindow(id));
        }
        let previous_len = self.modal_stack.len();
        self.modal_stack.retain(|entry| *entry != id);
        Ok(self.modal_stack.len() != previous_len)
    }

    /// Captures pointer input for a window until explicitly released or destroyed.
    pub fn capture_mouse(&mut self, id: WindowId) -> Result<(), WindowManagerError> {
        if !self.windows.contains_key(&id) {
            return Err(WindowManagerError::UnknownWindow(id));
        }
        if let Some(owner) = self.mouse_capture {
            return Err(WindowManagerError::MouseAlreadyCaptured(owner));
        }
        self.mouse_capture = Some(id);
        Ok(())
    }

    /// Releases mouse capture only when called by its current owner.
    pub fn release_mouse(&mut self, id: WindowId) -> Result<bool, WindowManagerError> {
        if !self.windows.contains_key(&id) {
            return Err(WindowManagerError::UnknownWindow(id));
        }
        if self.mouse_capture == Some(id) {
            self.mouse_capture = None;
            return Ok(true);
        }
        Ok(false)
    }

    /// Sets keyboard focus. Focus requests climb the parent chain until a system
    /// callback accepts them, matching the upstream focus negotiation contract.
    pub fn set_focus<D: WindowCallbackDispatcher>(
        &mut self,
        target: Option<WindowId>,
        dispatcher: &mut D,
    ) -> Result<bool, WindowManagerError> {
        if let Some(id) = target {
            let window = self.windows.get(&id).ok_or(WindowManagerError::UnknownWindow(id))?;
            if window.definition.status.contains(WindowStatus::NOFOCUS) {
                return Ok(false);
            }
        }

        if self.keyboard_focus == target {
            return Ok(true);
        }
        if let Some(previous) = self.keyboard_focus {
            let callback = self.windows.get(&previous).map_or_else(
                String::new,
                |window| window.definition.callbacks.system.clone(),
            );
            self.dispatch_system(
                previous,
                &callback,
                WindowSystemMessage::FocusChanged(false),
                dispatcher,
            );
        }
        self.keyboard_focus = target;

        let Some(id) = target else {
            return Ok(true);
        };
        let mut current = Some(id);
        let mut accepted = false;
        while let Some(window_id) = current {
            let parent = self.windows.get(&window_id).and_then(|window| window.parent);
            let callback = self.windows.get(&window_id).map_or_else(
                String::new,
                |window| window.definition.callbacks.system.clone(),
            );
            if self.dispatch_system(
                window_id,
                &callback,
                WindowSystemMessage::FocusChanged(true),
                dispatcher,
            ) == WindowCallbackResult::WantsFocus(true)
            {
                accepted = true;
                break;
            }
            current = parent;
        }
        if !accepted {
            self.keyboard_focus = None;
        }
        Ok(accepted)
    }

    /// Registers the explicit tab traversal order used by next_tab and previous_tab.
    pub fn register_tab_order(&mut self, windows: &[WindowId]) -> Result<(), WindowManagerError> {
        for id in windows {
            if !self.windows.contains_key(id) {
                return Err(WindowManagerError::UnknownWindow(*id));
            }
        }
        self.tab_order.clear();
        for id in windows {
            if !self.tab_order.contains(id) {
                self.tab_order.push(*id);
            }
        }
        Ok(())
    }

    /// Moves keyboard focus forward or backward through the registered tab order.
    ///
    /// Tab traversal is suppressed while a modal root is active. Hidden, disabled,
    /// and NOFOCUS windows are skipped.
    pub fn focus_next<D: WindowCallbackDispatcher>(
        &mut self,
        reverse: bool,
        dispatcher: &mut D,
    ) -> Result<bool, WindowManagerError> {
        if !self.modal_stack.is_empty() || self.tab_order.is_empty() {
            return Ok(false);
        }
        let len = self.tab_order.len();
        let current = self
            .keyboard_focus
            .and_then(|id| self.tab_order.iter().position(|candidate| *candidate == id));
        for offset in 1..=len {
            let index = match (current, reverse) {
                (Some(index), false) => (index + offset) % len,
                (Some(index), true) => (index + len - (offset % len)) % len,
                (None, false) => offset - 1,
                (None, true) => len - offset,
            };
            let candidate = self.tab_order[index];
            let Some(window) = self.windows.get(&candidate) else {
                continue;
            };
            if self.is_hidden(candidate)
                || !self.is_enabled(candidate)
                || window.definition.status.contains(WindowStatus::NOFOCUS)
            {
                continue;
            }
            return self.set_focus(Some(candidate), dispatcher);
        }
        Ok(false)
    }

    /// Finds the topmost enabled window at a display coordinate.
    ///
    /// Required status uses any-bit matching, as the upstream BitIsSet helper
    /// does. A modal root restricts hit-testing to its own subtree.
    #[must_use]
    pub fn hit_test(
        &self,
        point: WindowPoint,
        required: WindowStatus,
        forbidden: WindowStatus,
    ) -> Option<WindowId> {
        if let Some(modal) = self.modal_window() {
            return self.hit_test_root(modal, point, required, forbidden);
        }
        for root in &self.roots {
            let Some(window) = self.windows.get(root) else {
                continue;
            };
            let status = window.definition.status;
            if !status_matches(status, required, forbidden)
                || self.is_hidden(*root)
                || !self.is_enabled(*root)
                || !self.bounds(*root).is_some_and(|bounds| bounds.contains(point))
            {
                continue;
            }
            return self.hit_test_descendants(*root, point);
        }
        None
    }

    /// Routes one mouse event to the hit window, a captured subtree, or a grabbed window.
    ///
    /// Input callbacks bubble from the deepest hit window toward its root until
    /// one returns Handled. Button-down establishes the grab; button-up releases it.
    pub fn process_mouse<D: WindowCallbackDispatcher>(
        &mut self,
        event: MouseEvent,
        dispatcher: &mut D,
    ) -> bool {
        let point = event.position();
        let target = if let Some(capture) = self.mouse_capture {
            self.hit_test_descendants(capture, point)
        } else if let Some(grab) = self.grab_window {
            match event {
                MouseEvent::Moved { .. } | MouseEvent::ButtonUp { .. } => Some(grab),
                _ => self.hit_test(point, WindowStatus::empty(), WindowStatus::NOINPUT),
            }
        } else {
            self.hit_test(point, WindowStatus::empty(), WindowStatus::NOINPUT)
        };

        if matches!(event, MouseEvent::Moved { .. }) {
            self.update_mouse_region(target, dispatcher);
        }

        match event {
            MouseEvent::ButtonDown { .. } => {
                let Some(id) = target else {
                    return false;
                };
                self.grab_window = Some(id);
                let should_focus = if let Some(window) = self.windows.get_mut(&id) {
                    window.definition.status.insert(WindowStatus::ACTIVE);
                    !window.definition.status.contains(WindowStatus::NOFOCUS)
                } else {
                    false
                };
                if should_focus {
                    let _ = self.set_focus(Some(id), dispatcher);
                }
                self.dispatch_input_bubble(id, event.into(), dispatcher)
            }
            MouseEvent::ButtonUp { position, .. } => {
                let grabbed = self.grab_window;
                let deliver_to = grabbed.filter(|id| {
                    self.bounds(*id).is_some_and(|bounds| bounds.contains(position))
                        || self.windows.get(id).is_some_and(|window| {
                            window.definition.status.contains(WindowStatus::DRAGABLE)
                        })
                }).or_else(|| if grabbed.is_none() { target } else { None });
                if let Some(id) = grabbed {
                    if let Some(window) = self.windows.get_mut(&id) {
                        window.definition.status.remove(WindowStatus::ACTIVE);
                    }
                    self.grab_window = None;
                }
                deliver_to.is_some_and(|id| self.dispatch_input_bubble(id, event.into(), dispatcher))
            }
            _ => target.is_some_and(|id| self.dispatch_input_bubble(id, event.into(), dispatcher)),
        }
    }

    /// Routes a key/state pair from the focused window up through its ancestors.
    pub fn process_key<D: WindowCallbackDispatcher>(
        &self,
        key: u8,
        state: u8,
        dispatcher: &mut D,
    ) -> bool {
        if key == 0 {
            return false;
        }
        self.keyboard_focus.is_some_and(|id| {
            self.dispatch_input_bubble(id, WindowInputEvent::Key { key, state }, dispatcher)
        })
    }

    fn hit_test_root(
        &self,
        root: WindowId,
        point: WindowPoint,
        required: WindowStatus,
        forbidden: WindowStatus,
    ) -> Option<WindowId> {
        let window = self.windows.get(&root)?;
        if !status_matches(window.definition.status, required, forbidden)
            || self.is_hidden(root)
            || !self.is_enabled(root)
            || !self.bounds(root).is_some_and(|bounds| bounds.contains(point))
        {
            return None;
        }
        self.hit_test_descendants(root, point)
    }

    fn hit_test_descendants(&self, id: WindowId, point: WindowPoint) -> Option<WindowId> {
        let window = self.windows.get(&id)?;
        if self.is_hidden(id) {
            return None;
        }
        for child in &window.children {
            if self.is_hidden(*child)
                || !self.is_enabled(*child)
                || !self.bounds(*child).is_some_and(|bounds| bounds.contains(point))
            {
                continue;
            }
            return self.hit_test_descendants(*child, point).or(Some(*child));
        }
        Some(id)
    }

    fn dispatch_input_bubble<D: WindowCallbackDispatcher>(
        &self,
        target: WindowId,
        event: WindowInputEvent,
        dispatcher: &mut D,
    ) -> bool {
        let mut current = Some(target);
        while let Some(id) = current {
            let Some(window) = self.windows.get(&id) else {
                break;
            };
            if window.definition.status.contains(WindowStatus::DESTROYED) {
                break;
            }
            let parent = window.parent;
            let callback = window.definition.callbacks.input.clone();
            if !callback.is_empty()
                && dispatcher.input(id, &callback, event) == WindowCallbackResult::Handled
            {
                return true;
            }
            current = parent;
        }
        false
    }

    fn update_mouse_region<D: WindowCallbackDispatcher>(
        &mut self,
        target: Option<WindowId>,
        dispatcher: &mut D,
    ) {
        if self.mouse_region == target {
            return;
        }
        if let Some(previous) = self.mouse_region {
            let callback = self.windows.get(&previous).map_or_else(
                String::new,
                |window| window.definition.callbacks.system.clone(),
            );
            self.dispatch_system(
                previous,
                &callback,
                WindowSystemMessage::MouseLeft,
                dispatcher,
            );
        }
        self.mouse_region = target;
        if let Some(current) = target {
            let callback = self.windows.get(&current).map_or_else(
                String::new,
                |window| window.definition.callbacks.system.clone(),
            );
            self.dispatch_system(
                current,
                &callback,
                WindowSystemMessage::MouseEntered,
                dispatcher,
            );
        }
    }
}

fn status_matches(status: WindowStatus, required: WindowStatus, forbidden: WindowStatus) -> bool {
    (required.is_empty() || status.intersects(required)) && !status.intersects(forbidden)
}
