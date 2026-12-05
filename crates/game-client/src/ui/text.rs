//! Font-atlas text batching for retained WND windows.

use std::borrow::Cow;

use super::{GameClientUi, UiSpriteBatch, controls, sprites};
use sage_render::RenderError;
use sage_ui::{FontConfiguration, FontKey, FontLibrary, GadgetType, MappedImageCollection, WindowColor, WindowStatus};

impl GameClientUi {
    /// Builds mapped-image and font-atlas sprite batches in retained WND order.
    ///
    /// Text uses each window's explicit WND font or its layout default, with
    /// GlobalLanguage scaling, wrapping, and enabled/disabled/hilited text colors.
    ///
    /// # Errors
    ///
    /// Returns an error when sprite geometry or text layout input is invalid.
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
            if bounds.width <= 0 || bounds.height <= 0 {
                continue;
            }
            let Some(gadget) = self.windows.gadget(id) else {
                continue;
            };
            let text = match gadget.gadget_type() {
                GadgetType::EntryField => gadget
                    .entry_display_text()
                    .map_or_else(|| Cow::Borrowed(gadget.label()), Cow::Owned),
                GadgetType::ComboBox => gadget
                    .combo_box_text()
                    .map_or_else(|| Cow::Borrowed(gadget.label()), Cow::Borrowed),
                _ => Cow::Borrowed(gadget.label()),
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
                .is_some_and(|gadget| gadget.is_hovered());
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
        controls::append_control_visuals(
            self,
            &mut batches,
            fonts,
            configuration,
            display_size,
        )?;
        Ok(batches)
    }


}
