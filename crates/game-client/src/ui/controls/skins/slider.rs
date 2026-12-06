//! Authored slider track and thumb artwork.
//!
//! Split from `skins.rs` to keep each module under the file-length limit.

use sage_render::RenderError;
use sage_ui::{GadgetType, WindowBounds, WindowDefinition};

use super::super::super::{UiSpriteBatch, sprites};
use super::{
    has_authored_image, image_width, state_draw,
};

/// Draws a slider's authored track artwork.
///
/// `W3DGadgetHorizontalSliderImageDraw` tiles `disabledDrawData[0]` for the
/// filled boxes, `disabledDrawData[1]` for the blank boxes, and
/// `hiliteDrawData[0]` as the hover highlight. `W3DGadgetVerticalSliderImageDraw`
/// uses top/bottom/center pieces from the active state.
#[allow(clippy::cast_precision_loss)]
pub(in crate::ui::controls) fn draw_slider(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    definition: &WindowDefinition,
    kind: GadgetType,
    values: Option<(i32, i32, i32)>,
    enabled: bool,
    hovered: bool,
    opacity: f32,
) -> Result<bool, RenderError> {
    let Some((min, max, value)) = values else {
        return Ok(false);
    };
    match kind {
        GadgetType::HorizontalSlider => {
            draw_horizontal_slider(batches, bounds, definition, min, max, value, hovered, opacity)
        }
        GadgetType::VerticalSlider => draw_vertical_slider(
            batches,
            bounds,
            definition,
            enabled,
            hovered,
            opacity,
        ),
        _ => Ok(false),
    }
}

#[allow(clippy::cast_precision_loss)]
fn draw_horizontal_slider(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    definition: &WindowDefinition,
    min: i32,
    max: i32,
    value: i32,
    hovered: bool,
    opacity: f32,
) -> Result<bool, RenderError> {
    let fill = definition.disabled_draw.first();
    let blank = definition.disabled_draw.get(1);
    let (Some(fill), Some(blank)) = (fill, blank) else {
        return Ok(false);
    };
    let Some(box_width) = image_width(&fill.image) else {
        return Ok(false);
    };
    let padding = 2.0_f32;
    let x = bounds.x as f32;
    let y = bounds.y as f32;
    let selected = if max <= min {
        0.0
    } else {
        (value.saturating_sub(min) as f32 / max.saturating_sub(min) as f32).clamp(0.0, 1.0)
    };
    let max_selected_x = x + selected * bounds.width as f32;
    let mut start = x;
    let mut end = start + box_width;
    let mut boxes = 0_u32;
    let mut selected_boxes = 0_u32;
    while end < x + bounds.width as f32 {
        if start <= max_selected_x && end < x + bounds.width as f32 && value != min {
            selected_boxes += 1;
        }
        start = end + padding;
        end = start + box_width;
        boxes += 1;
    }
    if boxes == 0 {
        return Ok(false);
    }
    if hovered {
        let Some(highlight) = definition.hilite_draw.first() else {
            return Ok(false);
        };
        let highlight_y = y + box_width / 3.0;
        let highlight_x = x - (box_width + padding) / 2.0;
        for index in 0..=boxes {
            let px = highlight_x + index as f32 * (box_width + padding);
            let _ = sprites::push_cached_image(
                batches,
                &highlight.image,
                [px, highlight_y],
                [box_width + padding, box_width + padding],
                opacity,
            )?;
        }
    }
    for index in 0..boxes {
        let px = x + index as f32 * (box_width + padding);
        let draw = if index < selected_boxes { fill } else { blank };
        let _ = sprites::push_cached_image(
            batches,
            &draw.image,
            [px, y],
            [box_width, box_width],
            opacity,
        )?;
    }
    Ok(true)
}

#[allow(clippy::cast_precision_loss)]
fn draw_vertical_slider(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    definition: &WindowDefinition,
    enabled: bool,
    hovered: bool,
    opacity: f32,
) -> Result<bool, RenderError> {
    let state = state_draw(definition, enabled, hovered);
    if !has_authored_image(state.draws) {
        return Ok(false);
    }
    let x = bounds.x as f32;
    let y = bounds.y as f32;
    let height = bounds.height as f32;
    let Some(top) = state.draws.first() else {
        return Ok(false);
    };
    let Some(top_height) = sprites::cached_image(&top.image).map(|cached| cached.size[1]) else {
        return Ok(false);
    };
    let top_height = top_height.min(height * 0.5);
    let _ = sprites::push_cached_image(
        batches,
        &top.image,
        [x, y],
        [bounds.width as f32, top_height],
        opacity,
    )?;
    if let Some(bottom) = state.draws.get(1) {
        let bottom_height = sprites::cached_image(&bottom.image)
            .map_or(top_height, |cached| cached.size[1]);
        let bottom_height = bottom_height.min(height * 0.5);
        let _ = sprites::push_cached_image(
            batches,
            &bottom.image,
            [x, y + height - bottom_height],
            [bounds.width as f32, bottom_height],
            opacity,
        )?;
    }
    Ok(true)
}

