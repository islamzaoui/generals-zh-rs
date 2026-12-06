//! Individual retained-control drawing primitives.

use super::super::GameClientUi;
use sage_render::RenderError;
use sage_ui::{ColorRgba, FontConfiguration, FontKey, FontLibrary, GadgetType, WindowBounds};

use super::super::{UiSpriteBatch, sprites};

#[allow(clippy::cast_precision_loss)]
pub(super) fn draw_check_box(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    checked: bool,
    enabled: bool,
    hovered: bool,
    opacity: f32,
) -> Result<(), RenderError> {
    let edge = 13.0_f32.min(bounds.height.saturating_sub(4).max(8) as f32);
    let x = bounds.x as f32 + 4.0;
    let y = bounds.y as f32 + ((bounds.height as f32 - edge) * 0.5);
    let border = if enabled {
        ColorRgba::new(28, 34, 42, 255)
    } else {
        ColorRgba::new(88, 88, 88, 255)
    };
    sprites::push_ui_rect_with_opacity(batches, [x, y], [edge, edge], border, opacity)?;
    sprites::push_ui_rect_with_opacity(
        batches,
        [x + 1.0, y + 1.0],
        [edge - 2.0, edge - 2.0],
        if hovered {
            ColorRgba::new(178, 191, 202, 255)
        } else {
            ColorRgba::new(217, 221, 224, 255)
        },
        opacity,
    )?;
    if checked {
        sprites::push_ui_rect_with_opacity(
            batches,
            [x + 3.0, y + 3.0],
            [edge - 6.0, edge - 6.0],
            ColorRgba::new(35, 68, 96, 255),
            opacity,
        )?;
    }
    Ok(())
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn draw_radio_button(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    selected: bool,
    enabled: bool,
    hovered: bool,
    opacity: f32,
) -> Result<(), RenderError> {
    let edge = 13.0_f32.min(bounds.height.saturating_sub(4).max(8) as f32);
    let x = bounds.x as f32 + 4.0;
    let y = bounds.y as f32 + ((bounds.height as f32 - edge) * 0.5);
    sprites::push_ui_rect_with_opacity(
        batches,
        [x, y],
        [edge, edge],
        if enabled {
            ColorRgba::new(38, 44, 52, 255)
        } else {
            ColorRgba::new(90, 90, 90, 255)
        },
        opacity,
    )?;
    sprites::push_ui_rect_with_opacity(
        batches,
        [x + 2.0, y + 2.0],
        [edge - 4.0, edge - 4.0],
        if hovered {
            ColorRgba::new(202, 210, 218, 255)
        } else {
            ColorRgba::new(230, 232, 234, 255)
        },
        opacity,
    )?;
    if selected {
        sprites::push_ui_rect_with_opacity(
            batches,
            [x + 4.0, y + 4.0],
            [edge - 8.0, edge - 8.0],
            ColorRgba::new(35, 82, 124, 255),
            opacity,
        )?;
    }
    Ok(())
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn draw_slider(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    kind: GadgetType,
    values: Option<(i32, i32, i32)>,
    opacity: f32,
) -> Result<(), RenderError> {
    let Some((min, max, value)) = values else {
        return Ok(());
    };
    let fraction = if max <= min {
        0.0
    } else {
        (value.saturating_sub(min) as f32 / max.saturating_sub(min) as f32).clamp(0.0, 1.0)
    };
    let x = bounds.x as f32;
    let y = bounds.y as f32;
    let width = bounds.width as f32;
    let height = bounds.height as f32;
    let track = ColorRgba::new(34, 42, 50, 255);
    let fill = ColorRgba::new(77, 122, 158, 255);
    let thumb = ColorRgba::new(216, 222, 228, 255);
    match kind {
        GadgetType::HorizontalSlider => {
            let track_width = (width - 16.0).max(1.0);
            let track_x = x + 8.0;
            let track_y = y + (height - 4.0) * 0.5;
            sprites::push_ui_rect_with_opacity(
                batches,
                [track_x, track_y],
                [track_width, 4.0],
                track,
                opacity,
            )?;
            sprites::push_ui_rect_with_opacity(
                batches,
                [track_x, track_y],
                [track_width * fraction, 4.0],
                fill,
                opacity,
            )?;
            let thumb_x = track_x + (track_width - 10.0).max(0.0) * fraction;
            sprites::push_ui_rect_with_opacity(
                batches,
                [thumb_x, y + (height - 16.0) * 0.5],
                [10.0, 16.0_f32.min(height)],
                thumb,
                opacity,
            )?;
        }
        GadgetType::VerticalSlider => {
            let track_height = (height - 16.0).max(1.0);
            let track_y = y + 8.0;
            let track_x = x + (width - 4.0) * 0.5;
            sprites::push_ui_rect_with_opacity(
                batches,
                [track_x, track_y],
                [4.0, track_height],
                track,
                opacity,
            )?;
            sprites::push_ui_rect_with_opacity(
                batches,
                [track_x, track_y + track_height * (1.0 - fraction)],
                [4.0, track_height * fraction],
                fill,
                opacity,
            )?;
            let thumb_y = track_y + (track_height - 10.0).max(0.0) * (1.0 - fraction);
            sprites::push_ui_rect_with_opacity(
                batches,
                [x + (width - 16.0) * 0.5, thumb_y],
                [16.0_f32.min(width), 10.0],
                thumb,
                opacity,
            )?;
        }
        _ => {}
    }
    Ok(())
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn draw_progress(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    progress: u8,
    opacity: f32,
) -> Result<(), RenderError> {
    let x = bounds.x as f32;
    let y = bounds.y as f32;
    let width = (bounds.width - 2).max(1) as f32;
    let height = (bounds.height - 2).max(1) as f32;
    sprites::push_ui_rect_with_opacity(
        batches,
        [x + 1.0, y + 1.0],
        [width, height],
        ColorRgba::new(32, 42, 51, 255),
        opacity,
    )?;
    sprites::push_ui_rect_with_opacity(
        batches,
        [x + 1.0, y + 1.0],
        [width * f32::from(progress) / 100.0, height],
        ColorRgba::new(72, 132, 166, 255),
        opacity,
    )
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::too_many_arguments
)]
pub(super) fn draw_list_box(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    gadget: &sage_ui::Gadget,
    config: Option<sage_ui::ListBoxConfig>,
    selection: &[usize],
    offset: usize,
    key: Option<&FontKey>,
    fonts: &FontLibrary,
    configuration: &FontConfiguration,
    text_color: ColorRgba,
    opacity: f32,
) -> Result<(), RenderError> {
    let items = gadget.list_box_items().unwrap_or_default();
    let default_widths = [100];
    let widths = gadget.list_box_column_widths().unwrap_or(&default_widths);
    let visible_rows = config.map_or(0, |value| value.visible_rows);
    let row_height = config.map_or(20, |value| value.row_height).max(1);
    let available_width = bounds.width.saturating_sub(4).max(1);
    for (visible_row, index) in (offset..items.len()).take(visible_rows).enumerate() {
        let row_y = bounds
            .y
            .saturating_add((visible_row as i32).saturating_mul(row_height));
        if row_y >= bounds.y.saturating_add(bounds.height) {
            break;
        }
        let height = row_height.min(bounds.y.saturating_add(bounds.height).saturating_sub(row_y));
        let row_bounds = WindowBounds {
            x: bounds.x.saturating_add(2),
            y: row_y,
            width: available_width,
            height,
        };
        if selection.contains(&index) {
            sprites::push_ui_rect_with_opacity(
                batches,
                [row_bounds.x as f32, row_bounds.y as f32],
                [row_bounds.width as f32, row_bounds.height as f32],
                ColorRgba::new(51, 91, 126, 230),
                opacity,
            )?;
        }
        let mut column_x = row_bounds.x;
        let mut used_width = 0_i32;
        for (column, percentage) in widths.iter().enumerate() {
            let column_width = if column + 1 == widths.len() {
                available_width.saturating_sub(used_width).max(1)
            } else {
                (available_width.saturating_mul(i32::try_from(*percentage).unwrap_or(0)) / 100)
                    .max(1)
            };
            if let (Some(key), Some(cell)) = (key, gadget.list_box_cell(index, column)) {
                let cell_bounds = WindowBounds {
                    x: column_x,
                    y: row_y,
                    width: column_width.saturating_sub(4).max(1),
                    height,
                };
                let color = cell
                    .color
                    .map_or(text_color, |value| sprites::with_opacity(value, opacity));
                sprites::push_window_text(
                    batches,
                    cell_bounds,
                    &cell.text,
                    key,
                    fonts,
                    configuration,
                    color,
                    false,
                    true,
                )?;
            }
            column_x = column_x.saturating_add(column_width);
            used_width = used_width.saturating_add(column_width);
        }
    }
    Ok(())
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::too_many_arguments
)]
pub(super) fn draw_combo_box(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    items: &[sage_ui::ComboBoxItem],
    selected: Option<usize>,
    open: bool,
    config: Option<sage_ui::ComboBoxConfig>,
    key: Option<&FontKey>,
    fonts: &FontLibrary,
    configuration: &FontConfiguration,
    text_color: ColorRgba,
    opacity: f32,
) -> Result<(), RenderError> {
    let arrow_width = 14.0_f32.min(bounds.width as f32);
    let arrow_x = bounds.x as f32 + bounds.width as f32 - arrow_width;
    let arrow_y = bounds.y as f32 + (bounds.height as f32 - 5.0) * 0.5;
    sprites::push_ui_rect_with_opacity(
        batches,
        [arrow_x, arrow_y],
        [arrow_width, 5.0],
        ColorRgba::new(93, 105, 116, 255),
        opacity,
    )?;
    if !open {
        return Ok(());
    }
    let max_rows = config.map_or(8, |value| value.max_display);
    let row_height = bounds.height.max(18);
    for (row, index) in (0..items.len()).take(max_rows).enumerate() {
        let row_y = bounds
            .y
            .saturating_add(bounds.height)
            .saturating_add((row as i32).saturating_mul(row_height));
        let row_bounds = WindowBounds {
            x: bounds.x,
            y: row_y,
            width: bounds.width,
            height: row_height,
        };
        sprites::push_ui_rect_with_opacity(
            batches,
            [row_bounds.x as f32, row_bounds.y as f32],
            [row_bounds.width as f32, row_bounds.height as f32],
            if Some(index) == selected {
                ColorRgba::new(51, 91, 126, 250)
            } else {
                ColorRgba::new(29, 37, 46, 245)
            },
            opacity,
        )?;
        if let Some(key) = key {
            sprites::push_window_text(
                batches,
                row_bounds,
                &items[index].text,
                key,
                fonts,
                configuration,
                text_color,
                false,
                true,
            )?;
        }
    }
    Ok(())
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::too_many_arguments
)]
pub(super) fn draw_tab_control(
    ui: &GameClientUi,
    id: sage_ui::WindowId,
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    config: Option<sage_ui::TabControlConfig>,
    active: Option<usize>,
    key: Option<&FontKey>,
    fonts: &FontLibrary,
    configuration: &FontConfiguration,
    text_color: ColorRgba,
    opacity: f32,
) -> Result<(), RenderError> {
    let Some(config) = config else {
        return Ok(());
    };
    let Some(window) = ui.window_manager().window(id) else {
        return Ok(());
    };
    let count = config.tab_count.min(window.children().len());
    if count == 0 {
        return Ok(());
    }
    let horizontal = matches!(
        config.edge,
        sage_ui::TabEdge::Top | sage_ui::TabEdge::Bottom
    );
    let tab_size = if horizontal {
        config.tab_width
    } else {
        config.tab_height
    };
    let span = tab_size.saturating_mul(i32::try_from(count).unwrap_or(i32::MAX));
    let available = if horizontal {
        bounds.width
    } else {
        bounds.height
    };
    let offset = match config.orientation {
        sage_ui::TabOrientation::Center => available.saturating_sub(span) / 2,
        sage_ui::TabOrientation::Leading => 0,
        sage_ui::TabOrientation::Trailing => available.saturating_sub(span).max(0),
    };
    for index in 0..count {
        let child_id = window.children().iter().rev().nth(index).copied();
        let child = child_id.and_then(|child| ui.window_manager().window(child));
        let position = if horizontal {
            [
                bounds
                    .x
                    .saturating_add(offset)
                    .saturating_add((index as i32).saturating_mul(tab_size)),
                if config.edge == sage_ui::TabEdge::Top {
                    bounds.y
                } else {
                    bounds
                        .y
                        .saturating_add(bounds.height)
                        .saturating_sub(config.tab_height)
                },
            ]
        } else {
            [
                if config.edge == sage_ui::TabEdge::Left {
                    bounds.x
                } else {
                    bounds
                        .x
                        .saturating_add(bounds.width)
                        .saturating_sub(config.tab_width)
                },
                bounds
                    .y
                    .saturating_add(offset)
                    .saturating_add((index as i32).saturating_mul(tab_size)),
            ]
        };
        let size = [config.tab_width, config.tab_height];
        sprites::push_ui_rect_with_opacity(
            batches,
            [position[0] as f32, position[1] as f32],
            [size[0] as f32, size[1] as f32],
            if Some(index) == active {
                ColorRgba::new(64, 100, 132, 255)
            } else {
                ColorRgba::new(36, 47, 58, 255)
            },
            opacity,
        )?;
        if let (Some(child), Some(key)) = (child, key) {
            let label = ui.window_manager().gadget(child.id()).map_or(
                child.definition().text_label.as_str(),
                sage_ui::Gadget::label,
            );
            sprites::push_window_text(
                batches,
                WindowBounds {
                    x: position[0].saturating_add(2),
                    y: position[1],
                    width: size[0].saturating_sub(4).max(1),
                    height: size[1],
                },
                label,
                key,
                fonts,
                configuration,
                text_color,
                false,
                true,
            )?;
        }
    }
    Ok(())
}
