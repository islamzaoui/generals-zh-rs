//! Retained WND sprite batch construction.

use sage_render::{RenderError, SpriteBatch};
use sage_ui::{ColorRgba, DrawData, MappedImageCollection, WindowStatus};

use super::{GameClientUi, UiSpriteBatch, draw_callbacks, sprites};

impl GameClientUi {
    /// Builds contiguous, z-ordered WND sprite batches with optional atlas textures.
    ///
    /// Each batch binds at most one mapped-image texture. Consecutive draws with the
    /// same texture are combined without reordering windows or their border passes.
    ///
    /// # Errors
    ///
    /// Returns an error when a WND rectangle cannot be represented as a valid
    /// finite sprite quad.
    #[allow(clippy::too_many_lines)]
    pub fn build_sprite_batches(
        &self,
        images: &MappedImageCollection,
    ) -> Result<Vec<UiSpriteBatch>, RenderError> {
        let mut batches = Vec::new();
        let mut draw_order = self.windows.draw_order();
        for window in self.transition_overlay_windows() {
            if !draw_order.contains(&window) {
                draw_order.push(window);
            }
        }
        for id in draw_order {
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
                let draw = if grow.disabled_art {
                    window.definition().disabled_draw.first()
                } else {
                    window.definition().enabled_draw.first()
                };
                if let Some(draw) = draw {
                    let bounds = if grow.centered {
                        interpolate_centered_bounds(
                            grow.source_bounds,
                            grow.target_bounds,
                            grow.progress,
                        )
                    } else {
                        interpolate_bounds(grow.source_bounds, grow.target_bounds, grow.progress)
                    };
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
            let marker_override = self.transition_draw_overrides.get(&id);
            let draw_data = if !self.windows.is_enabled(id) {
                &window.definition().disabled_draw
            } else if let Some(draw) = marker_override {
                std::slice::from_ref(draw)
            } else if self
                .windows
                .gadget(id)
                .is_some_and(sage_ui::Gadget::is_hovered)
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
            draw_callbacks::append_window(
                &self.draw_callbacks,
                window.definition().callbacks.draw.as_str(),
                &mut batches,
                bounds,
                images,
                transition.opacity,
            )?;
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
        // The ControlBarArrow is a full-screen transition overlay, so draw it after all
        // ordinary WND windows regardless of the ButtonGeneral window's z-order.
        for window in self.control_bar_arrow_windows() {
            let Some(transition) = self.transition_visual(window) else {
                continue;
            };
            let (Some(arrow), Some(image)) = (
                transition.control_bar_arrow,
                self.control_bar_arrow_image.as_ref(),
            ) else {
                continue;
            };
            if arrow.alpha <= 0.0 {
                continue;
            }
            let draw = DrawData {
                image: image.name.clone(),
                color: ColorRgba {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
                border_color: ColorRgba::default(),
            };
            sprites::push_window_draw_data(
                &mut batches,
                arrow.bounds,
                &draw,
                false,
                images,
                arrow.alpha,
            )?;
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
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn interpolate_centered_bounds(
    source: sage_ui::WindowBounds,
    target: sage_ui::WindowBounds,
    progress: f32,
) -> sage_ui::WindowBounds {
    let mut bounds = interpolate_bounds(source, target, progress);
    bounds.x = source.x.saturating_add((source.width - bounds.width) / 2);
    bounds.y = source.y.saturating_add((source.height - bounds.height) / 2);
    bounds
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
