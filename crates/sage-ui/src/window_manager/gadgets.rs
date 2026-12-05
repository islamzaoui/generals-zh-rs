//! Retained-window integration for typed gadget state.

use super::{GameWindow, WindowId, WindowManager, WindowManagerError, WindowStatus};
use crate::gadget::{Gadget, GadgetInput, GadgetMessage};

impl GameWindow {
    /// Returns the typed runtime gadget state owned by this window.
    #[must_use]
    pub const fn gadget(&self) -> &Gadget {
        &self.gadget
    }
}

impl WindowManager {
    /// Returns a window's gadget state, or None when its ID is not live.
    #[must_use]
    pub fn gadget(&self, id: WindowId) -> Option<&Gadget> {
        self.windows.get(&id).map(|window| &window.gadget)
    }

    /// Returns mutable gadget state for programmatic control updates.
    ///
    /// # Errors
    ///
    /// Returns \`UnknownWindow\` when the ID is not owned by this manager.
    pub fn gadget_mut(&mut self, id: WindowId) -> Result<&mut Gadget, WindowManagerError> {
        self.windows
            .get_mut(&id)
            .map(|window| &mut window.gadget)
            .ok_or(WindowManagerError::UnknownWindow(id))
    }

    /// Applies one typed input event to a gadget.
    ///
    /// Hidden, disabled, \`NOINPUT\`, and \`NOT_READY\` windows ignore gadget input.
    /// Selection clears all other radio buttons sharing the same nonzero group
    /// and screen pair, including controls in other layouts.
    ///
    /// # Errors
    ///
    /// Returns \`UnknownWindow\` when the ID is not live.
    pub fn process_gadget_input(
        &mut self,
        id: WindowId,
        input: GadgetInput,
    ) -> Result<Vec<GadgetMessage>, WindowManagerError> {
        let Some(window) = self.windows.get(&id) else {
            return Err(WindowManagerError::UnknownWindow(id));
        };
        let status = window.definition.status;
        if self.is_hidden(id)
            || !self.is_enabled(id)
            || status.intersects(WindowStatus::NOINPUT | WindowStatus::NOT_READY)
        {
            return Ok(Vec::new());
        }

        let bounds = self.bounds(id).unwrap_or_default();
        let (messages, radio_identity) = {
            let Some(window) = self.windows.get_mut(&id) else {
                return Err(WindowManagerError::UnknownWindow(id));
            };
            let messages = window.gadget.handle_input(input, bounds);
            let radio_identity = if messages.contains(&GadgetMessage::Selected) {
                window.gadget.radio_identity()
            } else {
                None
            };
            (messages, radio_identity)
        };

        if let Some(identity) = radio_identity {
            for (other_id, window) in &mut self.windows {
                if *other_id != id && window.gadget.radio_identity() == Some(identity) {
                    window.gadget.unselect_radio();
                }
            }
        }
        Ok(messages)
    }
}
