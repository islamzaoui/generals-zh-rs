//! Public `GameClientUi` accessors for retained transition state.

use sage_ui::WindowId;

use super::super::GameClientUi;
use super::{
    ControlBarArrowImage, UiTransitionGroupDefinition, UiTransitionStyle, UiTransitionVisual,
};

impl GameClientUi {
    /// Sets or clears the mapped `GenArrow` image from the active `ControlBarScheme`.
    ///
    /// Call this when the active player side or compact `ControlBar` scheme changes.
    /// The image's logical dimensions are retained for the next `ControlBarArrow` group start.
    pub fn set_control_bar_arrow_image(&mut self, image: Option<ControlBarArrowImage>) {
        self.control_bar_arrow_image = image;
    }

    /// Registers a reusable WND transition group.
    pub fn register_transition_group(&mut self, definition: UiTransitionGroupDefinition) {
        self.transitions
            .definitions
            .insert(definition.name.to_ascii_lowercase(), definition);
    }

    fn apply_transition_visibility_changes(&mut self) {
        for (window, hidden) in self.transitions.take_visibility_changes() {
            if let Err(failure) = self.windows.set_hidden(window, hidden) {
                tracing::warn!(window = window.get(), %failure, "Could not apply transition window visibility");
            }
        }
    }

    /// Starts a named group or queues it behind the active group.
    pub fn set_transition_group(&mut self, name: &str, immediate: bool) {
        if let Some(definition) = self.transitions.definitions.get(&name.to_ascii_lowercase()) {
            for transition in &definition.windows {
                let target_name = match transition.style {
                    UiTransitionStyle::MainMenuScaleUp => {
                        Some("MainMenu.wnd:WinGrowMarker".to_owned())
                    }
                    UiTransitionStyle::MainMenuMediumScaleUp => {
                        Some(format!("{}Medium", transition.window_name))
                    }
                    UiTransitionStyle::MainMenuSmallScaleDown => {
                        Some(format!("{}Small", transition.window_name))
                    }
                    _ => None,
                };
                let draw = self
                    .windows
                    .find_window(&transition.window_name)
                    .and_then(|source| self.windows.window(source))
                    .and_then(|window| match transition.style {
                        UiTransitionStyle::MainMenuScaleUp => {
                            window.definition().disabled_draw.first()
                        }
                        UiTransitionStyle::MainMenuSmallScaleDown => {
                            window.definition().enabled_draw.first()
                        }
                        _ => None,
                    })
                    .cloned();
                if let (Some(target), Some(draw)) = (
                    target_name.and_then(|name| self.windows.find_window(&name)),
                    draw,
                ) {
                    self.transition_draw_overrides.insert(target, draw);
                }
            }
        }
        self.transitions.set_group(
            name,
            immediate,
            &self.windows,
            self.control_bar_arrow_image.as_ref(),
        );
        self.apply_transition_visibility_changes();
    }

    /// Reverses the active group, cancels a pending group, or replays a group in reverse.
    pub fn reverse_transition_group(&mut self, name: &str) {
        self.transitions
            .reverse_group(name, &self.windows, self.control_bar_arrow_image.as_ref());
        self.apply_transition_visibility_changes();
    }

    /// Removes a current or pending transition group.
    pub fn remove_transition_group(&mut self, name: &str, skip_pending: bool) {
        self.transitions.remove_group(name, skip_pending);
        self.apply_transition_visibility_changes();
    }

    /// Advances active transitions by a count of 30-Hz logical UI frames.
    pub fn advance_transitions(&mut self, delta_frames: f32) {
        self.transitions.update(delta_frames);
        self.apply_transition_visibility_changes();
    }

    /// Returns the active transition visual for a window, if one is running.
    #[must_use]
    pub fn transition_visual(&self, window: WindowId) -> Option<UiTransitionVisual> {
        self.transitions.visuals.get(&window).copied()
    }

    /// Returns windows with a transition overlay that must draw even while the WND is hidden.
    pub(crate) fn transition_overlay_windows(&self) -> Vec<WindowId> {
        self.transitions
            .visuals
            .iter()
            .filter_map(|(window, visual)| visual.main_menu_grow.map(|_| *window))
            .collect()
    }

    /// Returns windows that own an active full-screen `ControlBarArrow` overlay.
    pub(crate) fn control_bar_arrow_windows(&self) -> Vec<WindowId> {
        self.transitions
            .visuals
            .iter()
            .filter_map(|(window, visual)| visual.control_bar_arrow.map(|_| *window))
            .collect()
    }

    /// Returns the number of registered transition groups.
    #[must_use]
    pub fn transition_group_count(&self) -> usize {
        self.transitions.definitions.len()
    }

    /// Returns whether a named transition group was registered from the mounted INI assets.
    #[must_use]
    pub fn has_transition_group(&self, name: &str) -> bool {
        self.transitions
            .definitions
            .contains_key(&name.to_ascii_lowercase())
    }
}
