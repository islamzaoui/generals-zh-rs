//! Game-client orchestration for retained WND layouts and typed gadget messages.
//!
//! Platform adapters translate native window events into the platform-neutral
//! MouseEvent and GadgetInput values in sage-ui. This layer owns the UI
//! manager and forwards callback/message traffic to the game shell.

use std::collections::BTreeMap;

use sage_render::{RenderError, SpriteBatch};
use sage_ui::{DrawData, MappedImageCollection};

mod controls;
mod draw_callbacks;
mod sprites;
mod text;
mod transitions;
pub use transitions::{MainMenuGrowVisual, UiTransitionEvent, UiTransitionGroupDefinition, UiTransitionStyle, UiTransitionVisual, UiTransitionWindowDefinition};
use transitions::TransitionHandler;
pub use sprites::{UiSpriteBatch, font_texture_key};
use sage_ui::{
    GadgetInput, GadgetKey, GadgetKeyState, GadgetMessage, LayoutScript,
    MouseEvent, WindowCallbackDispatcher,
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
    tooltip_hover_frames: BTreeMap<WindowId, u32>,
    tooltip_overrides: BTreeMap<WindowId, Option<String>>,
    draw_callbacks: BTreeMap<String, Vec<DrawData>>,
    transitions: TransitionHandler,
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
        self.tooltip_hover_frames.retain(|id, _| {
            self.windows
                .gadget(*id)
                .is_some_and(|gadget| gadget.is_hovered())
                && !self.windows.is_hidden(*id)
        });
        self.tooltip_overrides.retain(|id, _| {
            self.windows
                .gadget(*id)
                .is_some_and(|gadget| gadget.is_hovered())
                && !self.windows.is_hidden(*id)
        });

        let mut pending_callbacks = Vec::new();
        for id in self.windows.draw_order() {
            if self.windows.is_hidden(id)
                || !self
                    .windows
                    .gadget(id)
                    .is_some_and(|gadget| gadget.is_hovered())
            {
                continue;
            }
            let frames = self.tooltip_hover_frames.entry(id).or_default();
            *frames = frames.saturating_add(1);
            let Some(window) = self.windows.window(id) else {
                continue;
            };
            let delay = u32::try_from(window.definition().tooltip_delay.max(0)).unwrap_or(u32::MAX);
            let callback = window.definition().callbacks.tooltip.clone();
            if !callback.is_empty()
                && !self.tooltip_overrides.contains_key(&id)
                && *frames >= delay
            {
                pending_callbacks.push((
                    id,
                    callback,
                    window.definition().tooltip_label.clone(),
                ));
            }
        }
        for (id, callback, label) in pending_callbacks {
            let value = dispatcher.tooltip(id, &callback, &label);
            self.tooltip_overrides.insert(id, value);
        }
    }

    /// Dispatches draw callbacks using the retained manager's WND z-order.
    pub fn draw<D: WindowCallbackDispatcher>(&self, dispatcher: &mut D) {
        self.windows.draw(dispatcher);
    }

    /// Builds contiguous, z-ordered WND sprite batches with optional atlas textures.
    ///
    /// Each batch binds at most one mapped-image texture. Consecutive draws with the
    /// same texture are combined without reordering windows or their border passes.
    ///
    /// # Errors
    ///
    /// Returns an error when a WND rectangle cannot be represented as a valid
    /// finite sprite quad.
    pub fn build_sprite_batches(
        &self,
        images: &MappedImageCollection,
    ) -> Result<Vec<UiSpriteBatch>, RenderError> {
        let mut batches = Vec::new();
        for id in self.windows.draw_order() {
            let hidden = self.windows.is_hidden(id);
            let Some(window) = self.windows.window(id) else {
                continue;
            };
            let status = window.status();
            let Some(bounds) = self.windows.bounds(id) else {
                continue;
            };
            let transition = self.transition_visual(id).unwrap_or_default();
            if let Some(grow) = transition.main_menu_grow {
                if let Some(draw) = window.definition().disabled_draw.first() {
                    let bounds = interpolate_bounds(
                        grow.source_bounds,
                        grow.target_bounds,
                        grow.progress,
                    );
                    sprites::push_window_draw_data(
                        &mut batches,
                        bounds,
                        draw,
                        false,
                        images,
                        transition.opacity,
                    )?;
                }
                continue;
            }
            let bounds = transition.transform_bounds(bounds);
            if hidden {
                if transition.full_fade_alpha > 0.0 {
                    sprites::push_transition_full_fade(
                        &mut batches,
                        bounds,
                        transition.full_fade_alpha,
                    )?;
                }
                continue;
            }
            if status.contains(WindowStatus::SEE_THRU) {
                continue;
            }
            if bounds.width <= 0 || bounds.height <= 0 || transition.opacity <= 0.0 {
                continue;
            }
            if transition.hide_window_content {
                continue;
            }
            let draw_data = if !self.windows.is_enabled(id) {
                &window.definition().disabled_draw
            } else if self
                .windows
                .gadget(id)
                .is_some_and(|gadget| gadget.is_hovered())
                && !window.definition().hilite_draw.is_empty()
            {
                &window.definition().hilite_draw
            } else {
                &window.definition().enabled_draw
            };
            for draw in draw_data {
                sprites::push_window_draw_data(
                    &mut batches,
                    bounds,
                    draw,
                    status.contains(WindowStatus::BORDER),
                    images,
                    transition.opacity,
                )?;
            }
            draw_callbacks::append_window(&self.draw_callbacks, window.definition().callbacks.draw.as_str(), &mut batches, bounds, images, transition.opacity)?;
            sprites::push_transition_flash(
                &mut batches,
                bounds,
                images,
                transition.opacity,
                transition.flash_fill_alpha,
                transition.flash_border_alpha,
                transition.flash_gradient_alpha,
            )?;
            if transition.full_fade_alpha > 0.0 {
                sprites::push_transition_full_fade(
                    &mut batches,
                    bounds,
                    transition.full_fade_alpha,
                )?;
            }
        }

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn interpolate_bounds(
    source: sage_ui::WindowBounds,
    target: sage_ui::WindowBounds,
    progress: f32,
) -> sage_ui::WindowBounds {
    let progress = progress.clamp(0.0, 1.0);
    let interpolate = |start: i32, end: i32| {
        let delta = end.saturating_sub(start);
        start.saturating_add((delta as f32 * progress).round() as i32)
    };
    sage_ui::WindowBounds {
        x: interpolate(source.x, target.x),
        y: interpolate(source.y, target.y),
        width: interpolate(source.width, target.width).max(1),
        height: interpolate(source.height, target.height).max(1),
    }
}

        Ok(batches)
    }

    /// Builds the color-only compatibility batch when no mapped-image collection is supplied.
    ///
    /// # Errors
    ///
    /// Returns an error when a WND rectangle cannot be represented as a valid
    /// finite sprite quad.
    pub fn build_sprite_batch(&self) -> Result<SpriteBatch, RenderError> {
        let batches = self.build_sprite_batches(&MappedImageCollection::default())?;
        Ok(batches
            .into_iter()
            .find(|batch| batch.texture.is_none())
            .map_or_else(SpriteBatch::default, |batch| batch.batch))
    }

    /// Routes one platform-neutral mouse event through the retained window tree
    /// and applies the corresponding typed gadget transition.
    ///
    /// Hit-testing, modal restriction, capture, grabs, focus negotiation, and
    /// callback bubbling remain owned by WindowManager. Pointer region changes
    /// produce gadget enter/leave events; primary-button drags update sliders.
    ///
    /// # Errors
    ///
    /// Returns UnknownWindow if a routed pointer target is destroyed during
    /// dispatch, or a gadget error if its input transition is invalid.
    pub fn process_mouse<D: GameClientUiDispatcher>(
        &mut self,
        event: MouseEvent,
        dispatcher: &mut D,
    ) -> Result<bool, WindowManagerError> {
        let previous_region = self.windows.mouse_region();
        let event_target = self.windows.mouse_target(event);
        let grab_window = self.windows.mouse_grab();
        let grab_button = self.windows.mouse_grab_button();
        let handled = self.windows.process_mouse(event, dispatcher);
        let current_region = self.windows.mouse_region();
        let mut gadget_handled = false;

        if previous_region != current_region {
            if let Some(previous) = previous_region {
                gadget_handled |= !self
                    .process_gadget_input(previous, GadgetInput::PointerLeave, dispatcher)?
                    .is_empty();
            }
            if let Some(current) = current_region {
                gadget_handled |= !self
                    .process_gadget_input(current, GadgetInput::PointerEnter, dispatcher)?
                    .is_empty();
            }
        }

        match event {
            MouseEvent::Moved { position } if grab_button == Some(sage_ui::MouseButton::Left) => {
                if let Some(target) = event_target {
                    gadget_handled |= !self
                        .process_gadget_input(
                            target,
                            GadgetInput::LeftDrag { position },
                            dispatcher,
                        )?
                        .is_empty();
                }
            }
            MouseEvent::ButtonDown { position, button } => {
                if let Some(target) = event_target {
                    let input = match button {
                        sage_ui::MouseButton::Left => Some(GadgetInput::LeftButtonDown { position }),
                        sage_ui::MouseButton::Right => Some(GadgetInput::RightButtonDown),
                        sage_ui::MouseButton::Middle => None,
                    };
                    if let Some(input) = input {
                        gadget_handled |= !self
                            .process_gadget_input(target, input, dispatcher)?
                            .is_empty();
                    }
                }
            }
            MouseEvent::ButtonUp { position, button } => {
                if let Some(target) = grab_window.or(event_target) {
                    let input = match button {
                        sage_ui::MouseButton::Left => Some(GadgetInput::LeftButtonUp { position }),
                        sage_ui::MouseButton::Right => Some(GadgetInput::RightButtonUp),
                        sage_ui::MouseButton::Middle => None,
                    };
                    if let Some(input) = input {
                        gadget_handled |= !self
                            .process_gadget_input(target, input, dispatcher)?
                            .is_empty();
                    }
                }
            }
            MouseEvent::Wheel { delta, .. } => {
                if let Some(target) = event_target {
                    gadget_handled |= !self
                        .process_gadget_input(target, GadgetInput::MouseWheel { delta }, dispatcher)?
                        .is_empty();
                }
            }
            MouseEvent::Moved { .. } => {}
        }

        Ok(handled || gadget_handled)
    }

    /// Sends an abstract key action to the currently focused retained gadget.
    ///
    /// This complements process_key, which preserves the original byte-oriented
    /// WND callback path. Platform adapters map native keys to GadgetKey values.
    ///
    /// # Errors
    ///
    /// Returns a gadget or window-manager error from the focused control.
    pub fn process_focused_gadget_key<D: GameClientUiDispatcher>(
        &mut self,
        key: GadgetKey,
        state: GadgetKeyState,
        dispatcher: &mut D,
    ) -> Result<Vec<GadgetMessage>, WindowManagerError> {
        let Some(window) = self.windows.keyboard_focus() else {
            if state == GadgetKeyState::Down {
                match key {
                    GadgetKey::FocusNext => {
                        self.windows.focus_next(false, dispatcher)?;
                    }
                    GadgetKey::FocusPrevious => {
                        self.windows.focus_next(true, dispatcher)?;
                    }
                    _ => {}
                }
            }
            return Ok(Vec::new());
        };
        self.process_gadget_input(window, GadgetInput::Key { key, state }, dispatcher)
    }

    /// Inserts a committed text character into the currently focused entry/combo control.
    ///
    /// # Errors
    ///
    /// Returns a gadget or window-manager error from the focused control.
    pub fn process_focused_text_character<D: GameClientUiDispatcher>(
        &mut self,
        character: char,
        dispatcher: &mut D,
    ) -> Result<Vec<GadgetMessage>, WindowManagerError> {
        let Some(window) = self.windows.keyboard_focus() else {
            return Ok(Vec::new());
        };
        self.process_gadget_input(window, GadgetInput::Character(character), dispatcher)
    }

    /// Commits text in the currently focused entry field or editable combo box.
    ///
    /// # Errors
    ///
    /// Returns a gadget or window-manager error from the focused control.
    pub fn commit_focused_text<D: GameClientUiDispatcher>(
        &mut self,
        dispatcher: &mut D,
    ) -> Result<Vec<GadgetMessage>, WindowManagerError> {
        let Some(window) = self.windows.keyboard_focus() else {
            return Ok(Vec::new());
        };
        self.process_gadget_input(window, GadgetInput::CommitText, dispatcher)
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

