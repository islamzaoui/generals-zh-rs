//! Mouse target selection and routed pointer transitions.

use super::{
    MouseButton, MouseEvent, WindowCallbackDispatcher, WindowId, WindowManager, WindowStatus,
};

impl WindowManager {
    /// Returns the current mouse-capture window.
    #[must_use]
    pub const fn mouse_capture(&self) -> Option<WindowId> {
        self.mouse_capture
    }

    /// Returns the window holding the current mouse-button grab.
    #[must_use]
    pub const fn mouse_grab(&self) -> Option<WindowId> {
        self.grab_window
    }

    /// Returns the button that established the current grab.
    #[must_use]
    pub const fn mouse_grab_button(&self) -> Option<MouseButton> {
        self.grab_button
    }

    /// Returns the most recent pointer region selected by mouse routing.
    #[must_use]
    pub const fn mouse_region(&self) -> Option<WindowId> {
        self.mouse_region
    }

    /// Resolves the window that will receive one mouse event.
    ///
    /// Button-up routing uses the existing grab and DRAGABLE rules, so callers
    /// that also update gadget state can use the same target as callback routing.
    #[must_use]
    pub fn mouse_target(&self, event: MouseEvent) -> Option<WindowId> {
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

        match event {
            MouseEvent::ButtonUp { position, .. } => self
                .grab_window
                .filter(|id| {
                    self.bounds(*id)
                        .is_some_and(|bounds| bounds.contains(position))
                        || self.windows.get(id).is_some_and(|window| {
                            window.definition.status.contains(WindowStatus::DRAGABLE)
                        })
                })
                .or_else(|| {
                    if self.grab_window.is_none() {
                        target
                    } else {
                        None
                    }
                }),
            _ => target,
        }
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
        let target = self.mouse_target(event);
        self.update_mouse_region(target, dispatcher);

        match event {
            MouseEvent::ButtonDown { button, .. } => {
                let Some(id) = target else {
                    return false;
                };
                self.grab_window = Some(id);
                self.grab_button = Some(button);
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
            MouseEvent::ButtonUp { .. } => {
                let grabbed = self.grab_window;
                if let Some(id) = grabbed {
                    if let Some(window) = self.windows.get_mut(&id) {
                        window.definition.status.remove(WindowStatus::ACTIVE);
                    }
                    self.grab_window = None;
                    self.grab_button = None;
                }
                target.is_some_and(|id| self.dispatch_input_bubble(id, event.into(), dispatcher))
            }
            _ => target.is_some_and(|id| self.dispatch_input_bubble(id, event.into(), dispatcher)),
        }
    }
}
