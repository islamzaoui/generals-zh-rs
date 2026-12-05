//! Game-client orchestration for retained WND layouts and typed gadget messages.
//!
//! Platform adapters translate native window events into the platform-neutral
//! MouseEvent and GadgetInput values in sage-ui. This layer owns the UI
//! manager and forwards callback/message traffic to the game shell.

use sage_render::{RenderError, SpriteBatch, SpriteQuad};
use sage_ui::MappedImageCollection;
use sage_ui::{
    ColorRgba, DrawData, GadgetInput, GadgetKey, GadgetKeyState, GadgetMessage, LayoutScript,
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
            if self.windows.is_hidden(id) {
                continue;
            }
            let Some(window) = self.windows.window(id) else {
                continue;
            };
            let status = window.status();
            if status.contains(WindowStatus::SEE_THRU) {
                continue;
            }
            let Some(bounds) = self.windows.bounds(id) else {
                continue;
            };
            if bounds.width <= 0 || bounds.height <= 0 {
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
                push_window_draw_data(
                    &mut batches,
                    bounds,
                    draw,
                    status.contains(WindowStatus::BORDER),
                    images,
                )?;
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

/// One contiguous set of WND sprites sharing a single texture binding.
#[derive(Debug, Default)]
pub struct UiSpriteBatch {
    /// Mounted virtual texture path, or None for solid-color quads.
    pub texture: Option<String>,
    /// Pixel-space quads in their original draw order.
    pub batch: SpriteBatch,
}

fn batch_for_texture<'a>(
    batches: &'a mut Vec<UiSpriteBatch>,
    texture: Option<&str>,
) -> &'a mut SpriteBatch {
    let matches_last = batches
        .last()
        .is_some_and(|batch| batch.texture.as_deref() == texture);
    if !matches_last {
        batches.push(UiSpriteBatch {
            texture: texture.map(str::to_owned),
            batch: SpriteBatch::default(),
        });
    }
    &mut batches.last_mut().expect("batch was just inserted").batch
}

#[allow(clippy::cast_precision_loss)]
fn push_window_draw_data(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: sage_ui::WindowBounds,
    draw: &DrawData,
    draw_border: bool,
    images: &MappedImageCollection,
) -> Result<(), RenderError> {
    let x = bounds.x as f32;
    let y = bounds.y as f32;
    let width = bounds.width as f32;
    let height = bounds.height as f32;

    let mapped_image = images.get(&draw.image);
    let color = rgba_color(draw.color);
    if let Some(image) = mapped_image {
        let command = image.draw_command(x, y, color);
        let texture_batch = batch_for_texture(batches, Some(&command.texture));
        texture_batch.push_with_uvs(
            SpriteQuad {
                position: [x, y],
                size: [width, height],
                uv_min: command.uv_min,
                uv_max: command.uv_max,
                color: command.color,
            },
            command.uv_corners,
        )?;
    } else if color[3] > 0.0 {
        batch_for_texture(batches, None).push(SpriteQuad {
            position: [x, y],
            size: [width, height],
            uv_min: [0.0, 0.0],
            uv_max: [1.0, 1.0],
            color,
        })?;
    }

    let border = if draw_border {
        rgba_color(draw.border_color)
    } else {
        [0.0; 4]
    };
    if border[3] == 0.0 {
        return Ok(());
    }
    let batch = batch_for_texture(batches, None);
    push_solid_quad(batch, [x, y], [width, 1.0_f32.min(height)], border)?;
    if height > 1.0 {
        push_solid_quad(batch, [x, y + height - 1.0], [width, 1.0], border)?;
    }
    if height > 2.0 {
        push_solid_quad(batch, [x, y + 1.0], [1.0_f32.min(width), height - 2.0], border)?;
        if width > 1.0 {
            push_solid_quad(
                batch,
                [x + width - 1.0, y + 1.0],
                [1.0, height - 2.0],
                border,
            )?;
        }
    }
    Ok(())
}

fn push_solid_quad(
    batch: &mut SpriteBatch,
    position: [f32; 2],
    size: [f32; 2],
    color: [f32; 4],
) -> Result<(), RenderError> {
    batch.push(SpriteQuad {
        position,
        size,
        uv_min: [0.0, 0.0],
        uv_max: [1.0, 1.0],
        color,
    })
}

fn rgba_color(color: ColorRgba) -> [f32; 4] {
    [
        f32::from(color.r) / 255.0,
        f32::from(color.g) / 255.0,
        f32::from(color.b) / 255.0,
        f32::from(color.a) / 255.0,
    ]
}
