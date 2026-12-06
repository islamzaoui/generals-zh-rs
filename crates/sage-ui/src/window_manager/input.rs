//! Focus, modal ownership, hit-testing, and input routing for the retained window tree.

use super::{
    GwmMessage, WindowCallbackDispatcher, WindowCallbackResult, WindowId, WindowManager,
    WindowManagerError, WindowStatus, WindowSystemMessage,
};
use gwm::gwm_message_data;

mod event;
mod gwm;
mod mouse;

pub use event::{MouseButton, MouseEvent, WindowInputEvent, WindowPoint};

impl WindowManager {
    /// Returns the current keyboard-focus window.
    #[must_use]
    pub const fn keyboard_focus(&self) -> Option<WindowId> {
        self.keyboard_focus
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
    ///
    /// # Errors
    ///
    /// Returns [`WindowManagerError::UnknownWindow`] if `id` is not owned by this
    /// manager, or [`WindowManagerError::ModalWindowMustBeRoot`] if it has a parent.
    pub fn set_modal(&mut self, id: WindowId) -> Result<(), WindowManagerError> {
        let window = self
            .windows
            .get(&id)
            .ok_or(WindowManagerError::UnknownWindow(id))?;
        if window.parent.is_some() {
            return Err(WindowManagerError::ModalWindowMustBeRoot(id));
        }
        self.modal_stack.retain(|entry| *entry != id);
        self.modal_stack.insert(0, id);
        Ok(())
    }

    /// Removes a window from the modal stack; returns false if it was not modal.
    ///
    /// # Errors
    ///
    /// Returns [`WindowManagerError::UnknownWindow`] if `id` is not owned by this manager.
    pub fn unset_modal(&mut self, id: WindowId) -> Result<bool, WindowManagerError> {
        if !self.windows.contains_key(&id) {
            return Err(WindowManagerError::UnknownWindow(id));
        }
        let previous_len = self.modal_stack.len();
        self.modal_stack.retain(|entry| *entry != id);
        Ok(self.modal_stack.len() != previous_len)
    }

    /// Captures pointer input for a window until explicitly released or destroyed.
    ///
    /// # Errors
    ///
    /// Returns [`WindowManagerError::UnknownWindow`] if `id` is not owned by this
    /// manager, or [`WindowManagerError::MouseAlreadyCaptured`] when another window
    /// already holds the capture.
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
    ///
    /// # Errors
    ///
    /// Returns [`WindowManagerError::UnknownWindow`] if `id` is not owned by this manager.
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
    ///
    /// # Errors
    ///
    /// Returns [`WindowManagerError::UnknownWindow`] if `target` is set and is not
    /// owned by this manager.
    pub fn set_focus<D: WindowCallbackDispatcher>(
        &mut self,
        target: Option<WindowId>,
        dispatcher: &mut D,
    ) -> Result<bool, WindowManagerError> {
        if let Some(id) = target {
            let window = self
                .windows
                .get(&id)
                .ok_or(WindowManagerError::UnknownWindow(id))?;
            if window.definition.status.contains(WindowStatus::NOFOCUS) {
                return Ok(false);
            }
        }

        if self.keyboard_focus == target {
            return Ok(true);
        }
        // Upstream `winSetFocus`: tell the old focus window it is losing focus
        // (GWM_INPUT_FOCUS with FALSE), then set the new focus and ask it, then
        // its ancestors, whether it wants focus (GWM_INPUT_FOCUS with TRUE).
        // The retained layer additionally mirrors the status bits requested by
        // the port: clear ACTIVE on the old window, set it on the new one.
        if let Some(previous) = self.keyboard_focus {
            if let Some(window) = self.windows.get_mut(&previous) {
                window.definition.status.remove(WindowStatus::ACTIVE);
            }
            let callback = self
                .windows
                .get(&previous)
                .map_or_else(String::new, |window| {
                    window.definition.callbacks.system.clone()
                });
            self.dispatch_system(
                previous,
                &callback,
                WindowSystemMessage::FocusChanged(false),
                dispatcher,
            );
            self.send_system_message(previous, GwmMessage::InputFocus, 0, 0, dispatcher);
        }
        self.keyboard_focus = target;

        let Some(id) = target else {
            return Ok(true);
        };
        let mut current = Some(id);
        let mut accepted = false;
        let mut accepted_window = id;
        while let Some(window_id) = current {
            let parent = self
                .windows
                .get(&window_id)
                .and_then(|window| window.parent);
            let callback = self
                .windows
                .get(&window_id)
                .map_or_else(String::new, |window| {
                    window.definition.callbacks.system.clone()
                });
            let legacy = self.dispatch_system(
                window_id,
                &callback,
                WindowSystemMessage::FocusChanged(true),
                dispatcher,
            ) == WindowCallbackResult::WantsFocus(true);
            // A GWM_INPUT_FOCUS(TRUE) handler accepts focus by returning Handled.
            let typed = self
                .send_system_message(window_id, GwmMessage::InputFocus, 1, 0, dispatcher)
                .is_handled();
            if legacy || typed {
                accepted = true;
                accepted_window = window_id;
                break;
            }
            current = parent;
        }
        if accepted {
            if let Some(window) = self.windows.get_mut(&accepted_window) {
                window.definition.status.insert(WindowStatus::ACTIVE);
            }
        } else {
            self.keyboard_focus = None;
        }
        Ok(accepted)
    }

    /// Registers the explicit tab traversal order used by `next_tab` and `previous_tab`.
    ///
    /// # Errors
    ///
    /// Returns [`WindowManagerError::UnknownWindow`] if any listed window is not
    /// owned by this manager. The previous tab order is kept in that case.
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
    ///
    /// # Errors
    ///
    /// Propagates any error from [`Self::set_focus`].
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
    /// Required status uses any-bit matching, as the upstream `BitIsSet` helper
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
                || !self
                    .bounds(*root)
                    .is_some_and(|bounds| bounds.contains(point))
            {
                continue;
            }
            return self.hit_test_descendants(*root, point);
        }
        None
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
            || !self
                .bounds(root)
                .is_some_and(|bounds| bounds.contains(point))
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
                || !self
                    .bounds(*child)
                    .is_some_and(|bounds| bounds.contains(point))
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
        let typed_message = self.gwm_for_input(target, event);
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
            if let Some(message) = typed_message {
                let (data1, data2) = gwm_message_data(message, event);
                if self
                    .send_input_message(id, message, data1, data2, dispatcher)
                    .is_handled()
                {
                    return true;
                }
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
            let callback = self
                .windows
                .get(&previous)
                .map_or_else(String::new, |window| {
                    window.definition.callbacks.system.clone()
                });
            self.dispatch_system(
                previous,
                &callback,
                WindowSystemMessage::MouseLeft,
                dispatcher,
            );
            // Upstream `winProcessMouseEvent`: leaving is an input message.
            self.send_input_message(previous, GwmMessage::MouseLeaving, 0, 0, dispatcher);
        }
        self.mouse_region = target;
        if let Some(current) = target {
            let callback = self
                .windows
                .get(&current)
                .map_or_else(String::new, |window| {
                    window.definition.callbacks.system.clone()
                });
            self.dispatch_system(
                current,
                &callback,
                WindowSystemMessage::MouseEntered,
                dispatcher,
            );
            // Upstream `winProcessMouseEvent`: entering is an input message.
            self.send_input_message(current, GwmMessage::MouseEntering, 0, 0, dispatcher);
        }
    }
}

fn status_matches(status: WindowStatus, required: WindowStatus, forbidden: WindowStatus) -> bool {
    (required.is_empty() || status.intersects(required)) && !status.intersects(forbidden)
}
