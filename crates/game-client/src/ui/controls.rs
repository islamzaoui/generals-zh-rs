//! Visible retained-control states layered over WND backgrounds and labels.

mod detail;
mod skins;

use super::GameClientUi;
use sage_render::RenderError;
use sage_ui::{ColorRgba, FontConfiguration, FontKey, FontLibrary, GadgetType, WindowColor};

use super::{UiSpriteBatch, sprites};

/// Adds visible geometry for retained controls that carry mutable gadget state.
#[allow(clippy::too_many_lines)]
pub(super) fn append_control_visuals(
    ui: &GameClientUi,
    batches: &mut Vec<UiSpriteBatch>,
    fonts: &FontLibrary,
    configuration: &FontConfiguration,
    display_size: [u32; 2],
) -> Result<(), RenderError> {
    for id in ui.window_manager().draw_order() {
        if ui.window_manager().is_hidden(id) {
            continue;
        }
        let Some(window) = ui.window_manager().window(id) else {
            continue;
        };
        let Some(gadget) = ui.window_manager().gadget(id) else {
            continue;
        };
        let Some(bounds) = ui.window_manager().bounds(id) else {
            continue;
        };
        let transition = ui.transition_visual(id).unwrap_or_default();
        let bounds = transition.transform_bounds(bounds);
        if bounds.width <= 0
            || bounds.height <= 0
            || transition.opacity <= 0.0
            || transition.hide_window_content
        {
            continue;
        }

        let enabled = ui.window_manager().is_enabled(id);
        let hovered = gadget.is_hovered();
        let fallback = ui
            .window_manager()
            .layout_defaults(window.layout())
            .and_then(|defaults| match defaults.text_color {
                WindowColor::Rgb(red, green, blue) => Some(ColorRgba::new(red, green, blue, 255)),
                WindowColor::Undefined => None,
            })
            .unwrap_or(ColorRgba::new(236, 236, 236, 255));
        let text_color = window.definition().text_colors.map_or(fallback, |colors| {
            if !enabled {
                colors.disabled
            } else if hovered {
                colors.hilite
            } else {
                colors.enabled
            }
        });
        let text_color = sprites::with_opacity(text_color, transition.opacity);
        let key = resolve_font_key(ui, window, configuration, fonts, display_size);

        match gadget.gadget_type() {
            GadgetType::PushButton => {
                skins::draw_push_button(
                    batches,
                    bounds,
                    window.definition(),
                    enabled,
                    hovered,
                    gadget.is_checked().unwrap_or(false),
                    transition.opacity,
                )?;
            }
            GadgetType::CheckBox => {
                let checked = gadget.is_checked().unwrap_or(false);
                if !skins::draw_check_box(
                    batches,
                    bounds,
                    window.definition(),
                    enabled,
                    hovered,
                    checked,
                    transition.opacity,
                )? {
                    detail::draw_check_box(
                        batches,
                        bounds,
                        checked,
                        enabled,
                        hovered,
                        transition.opacity,
                    )?;
                }
            }
            GadgetType::RadioButton => {
                let selected = gadget.is_radio_selected().unwrap_or(false);
                if !skins::draw_radio_button(
                    batches,
                    bounds,
                    window.definition(),
                    enabled,
                    hovered,
                    selected,
                    transition.opacity,
                )? {
                    detail::draw_radio_button(
                        batches,
                        bounds,
                        selected,
                        enabled,
                        hovered,
                        transition.opacity,
                    )?;
                }
            }
            GadgetType::HorizontalSlider | GadgetType::VerticalSlider => {
                let values = gadget.slider_values();
                if !skins::draw_slider(
                    batches,
                    bounds,
                    window.definition(),
                    gadget.gadget_type(),
                    values,
                    enabled,
                    hovered,
                    transition.opacity,
                )? {
                    detail::draw_slider(
                        batches,
                        bounds,
                        gadget.gadget_type(),
                        values,
                        transition.opacity,
                    )?;
                }
            }
            GadgetType::ProgressBar => {
                let progress = gadget.progress().unwrap_or(0);
                if !skins::draw_progress(
                    batches,
                    bounds,
                    window.definition(),
                    enabled,
                    hovered,
                    progress,
                    transition.opacity,
                )? {
                    detail::draw_progress(batches, bounds, progress, transition.opacity)?;
                }
            }
            GadgetType::ListBox => {
                let selection = gadget.list_box_selection().unwrap_or_default();
                detail::draw_list_box(
                    batches,
                    bounds,
                    gadget,
                    gadget.list_box_config(),
                    &selection,
                    gadget.list_box_scroll_offset().unwrap_or(0),
                    key.as_ref(),
                    fonts,
                    configuration,
                    text_color,
                    transition.opacity,
                )?;
            }
            GadgetType::ComboBox => {
                detail::draw_combo_box(
                    batches,
                    bounds,
                    gadget.combo_box_items().unwrap_or_default(),
                    gadget.combo_box_selected_index(),
                    gadget.combo_box_is_open().unwrap_or(false),
                    gadget.combo_box_config(),
                    key.as_ref(),
                    fonts,
                    configuration,
                    text_color,
                    transition.opacity,
                )?;
            }
            GadgetType::TabControl => {
                detail::draw_tab_control(
                    ui,
                    id,
                    batches,
                    bounds,
                    gadget.tab_control_config(),
                    gadget.active_tab(),
                    key.as_ref(),
                    fonts,
                    configuration,
                    text_color,
                    transition.opacity,
                )?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn resolve_font_key(
    ui: &GameClientUi,
    window: &sage_ui::GameWindow,
    configuration: &FontConfiguration,
    fonts: &FontLibrary,
    display_size: [u32; 2],
) -> Option<FontKey> {
    let default_spec = ui
        .window_manager()
        .layout_defaults(window.layout())
        .and_then(|defaults| defaults.font.as_ref());
    let spec = window.definition().font.as_ref().or(default_spec);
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
    if fonts.get(&key).is_some() {
        Some(key)
    } else if fonts.get(&configuration.default_window_font).is_some() {
        Some(configuration.default_window_font.clone())
    } else {
        None
    }
}
