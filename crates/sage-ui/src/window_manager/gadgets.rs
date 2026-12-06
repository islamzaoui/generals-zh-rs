//! Retained-window integration for typed gadget state.

use super::{GameWindow, WindowId, WindowManager, WindowManagerError, WindowStatus};
use crate::gadget::{
    ComboBoxConfig, Gadget, GadgetInput, GadgetMessage, TabControlConfig,
};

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
    /// Returns `UnknownWindow` when the ID is not owned by this manager.
    pub fn gadget_mut(&mut self, id: WindowId) -> Result<&mut Gadget, WindowManagerError> {
        self.windows
            .get_mut(&id)
            .map(|window| &mut window.gadget)
            .ok_or(WindowManagerError::UnknownWindow(id))
    }

    /// Configures the editable/drop-down behavior of a combo box.
    ///
    /// # Errors
    ///
    /// Returns `UnknownWindow` for an unknown window or a gadget error for an invalid
    /// configuration or a window that is not a combo box.
    pub fn set_combo_box_config(
        &mut self,
        id: WindowId,
        config: ComboBoxConfig,
    ) -> Result<(), WindowManagerError> {
        self.gadget_mut(id)?.set_combo_box_config(config)?;
        Ok(())
    }

    /// Configures a tab strip and synchronizes visibility of its child panes.
    ///
    /// Child panes follow WND definition order: child index zero is the first pane.
    ///
    /// # Errors
    ///
    /// Returns `UnknownWindow` for an unknown window or a gadget error for invalid
    /// configuration or a window that is not a tab control.
    pub fn set_tab_control_config(
        &mut self,
        id: WindowId,
        config: TabControlConfig,
    ) -> Result<(), WindowManagerError> {
        self.gadget_mut(id)?.set_tab_control_config(config)?;
        self.update_tab_pane_visibility(id)
    }

    /// Enables or disables a tab and refreshes the active pane.
    ///
    /// # Errors
    ///
    /// Returns `UnknownWindow` for an unknown window or a gadget error for an invalid
    /// tab index or a window that is not a tab control.
    pub fn set_tab_disabled(
        &mut self,
        id: WindowId,
        index: usize,
        disabled: bool,
    ) -> Result<bool, WindowManagerError> {
        let changed = self.gadget_mut(id)?.set_tab_disabled(index, disabled)?;
        self.update_tab_pane_visibility(id)?;
        Ok(changed)
    }

    /// Selects a tab and updates the visibility of its child panes.
    ///
    /// # Errors
    ///
    /// Returns `UnknownWindow` for an unknown window or a gadget error for an invalid
    /// tab index or a window that is not a tab control.
    pub fn select_tab(
        &mut self,
        id: WindowId,
        index: usize,
    ) -> Result<bool, WindowManagerError> {
        let changed = self.gadget_mut(id)?.select_tab(index)?;
        self.update_tab_pane_visibility(id)?;
        Ok(changed)
    }

    /// Applies one typed input event to a gadget.
    ///
    /// Hidden, disabled, NOINPUT, and `NOT_READY` windows ignore gadget input.
    /// Selection clears all other radio buttons sharing the same nonzero group
    /// and screen pair, including controls in other layouts.
    ///
    /// # Errors
    ///
    /// Returns `UnknownWindow` when the ID is not live.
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
        let (messages, radio_identity, tab_changed) = {
            let Some(window) = self.windows.get_mut(&id) else {
                return Err(WindowManagerError::UnknownWindow(id));
            };
            let messages = window.gadget.handle_input(input, bounds);
            let radio_identity = if messages.contains(&GadgetMessage::Selected) {
                window.gadget.radio_identity()
            } else {
                None
            };
            let tab_changed = messages
                .iter()
                .any(|message| matches!(message, GadgetMessage::TabChanged { .. }));
            (messages, radio_identity, tab_changed)
        };

        if let Some(identity) = radio_identity {
            for (other_id, window) in &mut self.windows {
                if *other_id != id && window.gadget.radio_identity() == Some(identity) {
                    window.gadget.unselect_radio();
                }
            }
        }
        if tab_changed {
            self.update_tab_pane_visibility(id)?;
        }
        Ok(messages)
    }

    fn update_tab_pane_visibility(&mut self, id: WindowId) -> Result<(), WindowManagerError> {
        let (active, count, panes) = {
            let Some(window) = self.windows.get(&id) else {
                return Err(WindowManagerError::UnknownWindow(id));
            };
            let Some(config) = window.gadget.tab_control_config() else {
                return Ok(());
            };
            let active = window.gadget.active_tab();
            let panes = window.children.iter().rev().copied().collect::<Vec<_>>();
            (active, config.tab_count, panes)
        };

        for (index, pane_id) in panes.into_iter().enumerate() {
            if let Some(pane) = self.windows.get_mut(&pane_id) {
                if index < count && Some(index) == active {
                    pane.definition.status.remove(WindowStatus::HIDDEN);
                } else {
                    pane.definition.status.insert(WindowStatus::HIDDEN);
                }
            }
        }
        Ok(())
    }
}
