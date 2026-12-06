//! Font-atlas text batching for retained WND windows.

use std::borrow::Cow;

use super::{GameClientUi, UiSpriteBatch, controls, sprites};
use sage_render::RenderError;
use sage_ui::{
    ColorRgba, FontConfiguration, FontKey, FontLibrary, GadgetType, MappedImageCollection,
    TextLayoutOptions, WindowBounds, WindowColor, WindowId, WindowStatus,
};

impl GameClientUi {
    /// Builds a retained WND batch and appends viewport-sized transition overlays.
    ///
    /// # Errors
    ///
    /// Returns an error when sprite geometry cannot be represented by a finite quad.
    pub fn build_sprite_batches_for_viewport(
        &self,
        images: &MappedImageCollection,
        display_size: [u32; 2],
    ) -> Result<Vec<UiSpriteBatch>, RenderError> {
        let mut batches = self.build_sprite_batches(images)?;
        self.append_screen_fade_overlay(&mut batches, display_size)?;
        Ok(batches)
    }

    #[allow(clippy::cast_precision_loss)]
    pub(super) fn append_screen_fade_overlay(
        &self,
        batches: &mut Vec<UiSpriteBatch>,
        display_size: [u32; 2],
    ) -> Result<(), RenderError> {
        let alpha = self.screen_fade_alpha();
        if alpha > 0.0 {
            sprites::push_ui_rect_with_opacity(
                batches,
                [0.0, 0.0],
                [display_size[0].max(1) as f32, display_size[1].max(1) as f32],
                ColorRgba::new(0, 0, 0, 255),
                alpha,
            )?;
        }
        Ok(())
    }

    /// Returns true once a window has remained hovered for its WND tooltip delay.
    #[must_use]
    pub fn tooltip_ready(&self, id: WindowId, delay_frames: u32) -> bool {
        self.windows
            .gadget(id)
            .is_some_and(sage_ui::Gadget::is_hovered)
            && self
                .tooltip_hover_frames
                .get(&id)
                .is_some_and(|frames| *frames >= delay_frames)
    }

    /// Returns the visible static or callback-supplied tooltip text for a hovered window.
    #[must_use]
    pub fn tooltip_text(&self, id: WindowId) -> Option<&str> {
        let window = self.windows.window(id)?;
        if window.definition().callbacks.tooltip.is_empty() {
            let label = window.definition().tooltip_label.as_str();
            (!label.is_empty()).then_some(label)
        } else {
            self.tooltip_overrides.get(&id).and_then(Option::as_deref)
        }
    }

    /// Builds mapped-image and font-atlas sprite batches in retained WND order.
    ///
    /// Text uses each window's explicit WND font or its layout default, with
    /// `GlobalLanguage` scaling, wrapping, and enabled/disabled/hilited text colors.
    ///
    /// # Errors
    ///
    /// Returns an error when sprite geometry or text layout input is invalid.
    #[allow(clippy::too_many_lines)]
    pub fn build_sprite_batches_with_fonts(
        &self,
        images: &MappedImageCollection,
        fonts: &FontLibrary,
        configuration: &FontConfiguration,
        display_size: [u32; 2],
    ) -> Result<Vec<UiSpriteBatch>, RenderError> {
        let mut batches = self.build_sprite_batches(images)?;
        for id in self.windows.draw_order() {
            if self.windows.is_hidden(id) {
                continue;
            }
            let Some(window) = self.windows.window(id) else {
                continue;
            };
            let Some(bounds) = self.windows.bounds(id) else {
                continue;
            };
            let transition = self.transition_visual(id).unwrap_or_default();
            let bounds = transition.transform_bounds(bounds);
            if bounds.width <= 0 || bounds.height <= 0 || transition.opacity <= 0.0 {
                continue;
            }
            let Some(gadget) = self.windows.gadget(id) else {
                continue;
            };
            let text = if let Some(value) = transition.count_up_value {
                Cow::Owned(value.to_string())
            } else {
                match gadget.gadget_type() {
                    GadgetType::EntryField => gadget
                        .entry_display_text()
                        .map_or_else(|| Cow::Borrowed(gadget.label()), Cow::Owned),
                    GadgetType::ComboBox => gadget
                        .combo_box_text()
                        .map_or_else(|| Cow::Borrowed(gadget.label()), Cow::Borrowed),
                    _ => Cow::Borrowed(gadget.label()),
                }
            };
            if transition.hide_window_content
                && transition.text_reveal_characters.is_none()
                && transition.count_up_value.is_none()
            {
                continue;
            }
            let text = if let Some(character_count) = transition.text_reveal_characters {
                Cow::Owned(text.chars().take(character_count).collect())
            } else {
                text
            };
            if text.trim().is_empty() || text.starts_with("GUI:") {
                continue;
            }

            let spec = window.definition().font.as_ref().or_else(|| {
                self.windows
                    .layout_defaults(window.layout())
                    .and_then(|defaults| defaults.font.as_ref())
            });
            let key = spec.map_or_else(
                || configuration.default_window_font.clone(),
                |spec| {
                    let size = configuration
                        .adjusted_point_size(
                            spec.size,
                            display_size[0].max(1),
                            display_size[1].max(1),
                            None,
                        )
                        .unwrap_or(spec.size);
                    FontKey::new(&spec.name, size, spec.bold)
                        .unwrap_or_else(|_| configuration.default_window_font.clone())
                },
            );
            let key = if fonts.get(&key).is_some() {
                key
            } else {
                configuration.default_window_font.clone()
            };

            let status = window.status();
            let enabled = self.windows.is_enabled(id);
            let hovered = self
                .windows
                .gadget(id)
                .is_some_and(sage_ui::Gadget::is_hovered);
            let fallback = self
                .windows
                .layout_defaults(window.layout())
                .and_then(|defaults| match defaults.text_color {
                    WindowColor::Rgb(red, green, blue) => {
                        Some(sage_ui::ColorRgba::new(red, green, blue, 255))
                    }
                    WindowColor::Undefined => None,
                })
                .unwrap_or(sage_ui::ColorRgba::new(255, 255, 255, 255));
            let color = window.definition().text_colors.map_or(fallback, |colors| {
                if !enabled {
                    colors.disabled
                } else if hovered {
                    colors.hilite
                } else {
                    colors.enabled
                }
            });
            let color = sprites::with_opacity(color, transition.opacity);
            sprites::push_window_text(
                &mut batches,
                bounds,
                text.as_ref(),
                &key,
                fonts,
                configuration,
                color,
                status.contains(WindowStatus::WRAP_CENTERED),
                status.contains(WindowStatus::ONE_LINE),
            )?;
        }
        controls::append_control_visuals(self, &mut batches, fonts, configuration, display_size)?;
        append_tooltips(self, &mut batches, fonts, configuration, display_size)?;
        self.append_screen_fade_overlay(&mut batches, display_size)?;
        Ok(batches)
    }
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::too_many_lines
)]
fn append_tooltips(
    ui: &GameClientUi,
    batches: &mut Vec<UiSpriteBatch>,
    fonts: &FontLibrary,
    configuration: &FontConfiguration,
    display_size: [u32; 2],
) -> Result<(), RenderError> {
    let key = if fonts.get(&configuration.tooltip_font).is_some() {
        &configuration.tooltip_font
    } else {
        &configuration.default_window_font
    };
    let Some(atlas) = fonts.get(key) else {
        return Ok(());
    };
    let viewport_width = i32::try_from(display_size[0]).unwrap_or(i32::MAX);
    let viewport_height = i32::try_from(display_size[1]).unwrap_or(i32::MAX);
    for id in ui.windows.draw_order() {
        if !ui.tooltip_ready(
            id,
            ui.windows.window(id).map_or(0, |window| {
                u32::try_from(window.definition().tooltip_delay.max(0)).unwrap_or(u32::MAX)
            }),
        ) {
            continue;
        }
        let Some(tooltip) = ui.tooltip_text(id) else {
            continue;
        };
        if tooltip.trim().is_empty() || tooltip.starts_with("GUI:") {
            continue;
        }
        let Some(bounds) = ui.windows.bounds(id) else {
            continue;
        };
        let transition = ui.transition_visual(id).unwrap_or_default();
        if transition.opacity <= 0.0 || transition.hide_window_content {
            continue;
        }
        let bounds = transition.transform_bounds(bounds);
        let layout = atlas
            .layout_text(
                tooltip,
                TextLayoutOptions {
                    max_width: Some(260.0),
                    center_lines: false,
                    hard_wrap: configuration.use_hard_word_wrap,
                },
            )
            .map_err(|failure| RenderError::InvalidBatch(failure.to_string()))?;
        if layout.glyphs.is_empty() {
            continue;
        }
        let width = (layout.width.ceil() as i32 + 12).clamp(36, 272);
        let height = (layout.height.ceil() as i32 + 8).max(20);
        let max_x = viewport_width.saturating_sub(width).max(0);
        let x = bounds.x.clamp(0, max_x);
        let below = bounds.y.saturating_add(bounds.height).saturating_add(5);
        let above = bounds.y.saturating_sub(height).saturating_sub(5);
        let y = if below.saturating_add(height) <= viewport_height {
            below
        } else {
            above.clamp(0, viewport_height.saturating_sub(height).max(0))
        };

        sprites::push_ui_rect_with_opacity(
            batches,
            [x as f32, y as f32],
            [width as f32, height as f32],
            ColorRgba::new(20, 25, 31, 242),
            transition.opacity,
        )?;
        let border = ColorRgba::new(150, 164, 176, 255);
        sprites::push_ui_rect_with_opacity(
            batches,
            [x as f32, y as f32],
            [width as f32, 1.0],
            border,
            transition.opacity,
        )?;
        sprites::push_ui_rect_with_opacity(
            batches,
            [x as f32, (y + height - 1) as f32],
            [width as f32, 1.0],
            border,
            transition.opacity,
        )?;
        sprites::push_ui_rect_with_opacity(
            batches,
            [x as f32, y as f32],
            [1.0, height as f32],
            border,
            transition.opacity,
        )?;
        sprites::push_ui_rect_with_opacity(
            batches,
            [(x + width - 1) as f32, y as f32],
            [1.0, height as f32],
            border,
            transition.opacity,
        )?;
        sprites::push_window_text(
            batches,
            WindowBounds {
                x: x + 6,
                y: y + 4,
                width: width - 12,
                height: height - 8,
            },
            tooltip,
            key,
            fonts,
            configuration,
            sprites::with_opacity(ColorRgba::new(248, 248, 248, 255), transition.opacity),
            false,
            false,
        )?;
    }
    Ok(())
}
