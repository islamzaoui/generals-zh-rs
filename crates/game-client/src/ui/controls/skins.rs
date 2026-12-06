//! Authored WND gadget artwork selection and composition.
//!
//! The `.wnd` parser retains each window's `ENABLEDDRAWDATA`,
//! `DISABLEDDRAWDATA`, and `HILITEDDRAWDATA` lists as [`DrawData`] entries. This
//! module ports the image-index selection and piece composition from the pinned
//! W3D gadget draw callbacks so controls use their authored artwork instead of
//! the procedural fallback when an image is available.
//!
//! Ported from:
//! - `Core/GameEngineDevice/Source/W3DDevice/GameClient/GUI/W3DGameWindow.cpp`
//!   (`W3DGameWinDefaultDraw`: disabled beats hilited beats enabled, and
//!   `WIN_STATUS_IMAGE` draws the state image for the whole control).
//! - `Core/GameEngineDevice/Source/W3DDevice/GameClient/GUI/Gadget/W3DPushButton.cpp`
//!   (`W3DGadgetPushButtonImageDrawOne`).
//! - `Core/GameEngineDevice/Source/W3DDevice/GameClient/GUI/Gadget/W3DCheckBox.cpp`
//!   (`W3DGadgetCheckBoxImageDraw`).
//! - `Core/GameEngineDevice/Source/W3DDevice/GameClient/GUI/Gadget/W3DRadioButton.cpp`
//!   (`W3DGadgetRadioButtonImageDraw`).
//! - `Core/GameEngineDevice/Source/W3DDevice/GameClient/GUI/Gadget/W3DHorizontalSlider.cpp`
//!   and `W3DVerticalSlider.cpp` (image draws).
//! - `Core/GameEngineDevice/Source/W3DDevice/GameClient/GUI/Gadget/W3DProgressBar.cpp`
//!   (`W3DGadgetProgressBarImageDraw`).
//! - `Core/GameEngineDevice/Source/W3DDevice/GameClient/GUI/Gadget/W3DTabControl.cpp`
//!   (`W3DGadgetTabControlImageDraw`).
//! - `Core/GameEngine/Include/GameClient/GadgetPushButton.h`,
//!   `GadgetCheckBox.h`, `GadgetRadioButton.h`, `GadgetSlider.h`, and
//!   `GadgetProgressBar.h` (draw-data index organization).

mod slider;

use sage_render::RenderError;
use sage_ui::{DrawData, WindowBounds, WindowDefinition};

use super::super::{UiSpriteBatch, sprites};

pub(super) use slider::draw_slider;

/// The background state selected for one control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum VisualState {
    /// `WIN_STATUS_ENABLED` is clear; this always wins.
    Disabled,
    /// Enabled and `WIN_STATE_HILITED`.
    Hilited,
    /// Enabled and not hilited.
    Enabled,
}

/// One state's authored draw-data list plus the state it came from.
pub(super) struct StateDraw<'a> {
    /// `ENABLEDDRAWDATA`, `DISABLEDDRAWDATA`, or `HILITEDDRAWDATA`.
    pub draws: &'a [DrawData],
    /// Which state list was selected.
    pub state: VisualState,
}

/// Selects the same state list the background pass uses.
///
/// `W3DGameWinDefaultDraw` checks `WIN_STATUS_ENABLED` first, then the hilited
/// state, then the enabled state. A window with no hilited artwork keeps using
/// its enabled artwork (the background pass does the same) so controls without
/// hover art do not lose their base skin.
#[must_use]
pub(super) fn state_draw<'a>(
    definition: &'a WindowDefinition,
    enabled: bool,
    hovered: bool,
) -> StateDraw<'a> {
    if !enabled {
        StateDraw {
            draws: &definition.disabled_draw,
            state: VisualState::Disabled,
        }
    } else if hovered && !definition.hilite_draw.is_empty() {
        StateDraw {
            draws: &definition.hilite_draw,
            state: VisualState::Hilited,
        }
    } else {
        StateDraw {
            draws: &definition.enabled_draw,
            state: VisualState::Enabled,
        }
    }
}

fn is_authored_image(draw: &DrawData) -> bool {
    !draw.image.trim().is_empty() && !draw.image.eq_ignore_ascii_case("NoImage")
}

fn has_authored_image(draws: &[DrawData]) -> bool {
    draws.iter().any(|draw| {
        is_authored_image(draw) && sprites::cached_image(&draw.image).is_some()
    })
}

fn push_entry(
    batches: &mut Vec<UiSpriteBatch>,
    draws: &[DrawData],
    index: usize,
    position: [f32; 2],
    size: [f32; 2],
    opacity: f32,
) -> Result<bool, RenderError> {
    let Some(draw) = draws.get(index) else {
        return Ok(false);
    };
    if !is_authored_image(draw) {
        return Ok(false);
    }
    sprites::push_cached_image(batches, &draw.image, position, size, opacity)
}

fn push_entry_bounds(
    batches: &mut Vec<UiSpriteBatch>,
    draws: &[DrawData],
    index: usize,
    bounds: WindowBounds,
    opacity: f32,
) -> Result<bool, RenderError> {
    #[allow(clippy::cast_precision_loss)]
    push_entry(
        batches,
        draws,
        index,
        [bounds.x as f32, bounds.y as f32],
        [bounds.width as f32, bounds.height as f32],
        opacity,
    )
}

fn image_width(name: &str) -> Option<f32> {
    sprites::cached_image(name).map(|cached| cached.size[0])
}

/// Draws a push button's authored per-state image.
///
/// `W3DGadgetPushButtonImageDrawOne` starts from `enabledDrawData[0]` and swaps
/// to `[1]` of the active state when the button is selected. It uniquely uses
/// `hiliteDrawData[1]` for an enabled, selected button, which this function
/// preserves after trying the entry documented in `GadgetPushButton.h`.
#[allow(clippy::cast_precision_loss)]
pub(super) fn draw_push_button(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    definition: &WindowDefinition,
    enabled: bool,
    hovered: bool,
    checked: bool,
    opacity: f32,
) -> Result<bool, RenderError> {
    let state = state_draw(definition, enabled, hovered);
    let authored = has_authored_image(state.draws);
    if !authored {
        return Ok(false);
    }
    if checked {
        let mut pushed = push_entry_bounds(batches, state.draws, 1, bounds, opacity)?;
        if !pushed && state.state == VisualState::Enabled {
            pushed = push_entry_bounds(batches, &definition.hilite_draw, 1, bounds, opacity)?;
        }
        let _ = pushed;
    }
    Ok(true)
}

/// Draws a checkbox's authored unchecked/checked box artwork.
///
/// `W3DGadgetCheckBoxImageDraw` selects index `2` when `WIN_STATE_SELECTED` is
/// set and index `1` otherwise from the active state list. The box is drawn as
/// a square of `height - 6` pixels at `y + 3`, independent of the control's
/// full background image at index `0`.
#[allow(clippy::cast_precision_loss)]
pub(super) fn draw_check_box(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    definition: &WindowDefinition,
    enabled: bool,
    hovered: bool,
    checked: bool,
    opacity: f32,
) -> Result<bool, RenderError> {
    let state = state_draw(definition, enabled, hovered);
    if !has_authored_image(state.draws) {
        return Ok(false);
    }
    let edge = (bounds.height - 6).max(1) as f32;
    let position = [bounds.x as f32, bounds.y as f32 + 3.0];
    let _ = push_entry(
        batches,
        state.draws,
        usize::from(checked) + 1,
        position,
        [edge, edge],
        opacity,
    )?;
    Ok(true)
}

/// Draws a radio button's authored three-piece artwork.
///
/// `W3DGadgetRadioButtonImageDraw` checks `WIN_STATE_SELECTED` *before* the
/// enabled state, so a selected radio always uses `hiliteDrawData[3..=5]`.
/// Otherwise it uses `[0]` (left end), `[1]` (repeating center), and `[2]`
/// (right end) from the disabled/hilited/enabled list.
#[allow(clippy::cast_precision_loss)]
pub(super) fn draw_radio_button(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    definition: &WindowDefinition,
    enabled: bool,
    hovered: bool,
    selected: bool,
    opacity: f32,
) -> Result<bool, RenderError> {
    let state = state_draw(definition, enabled, hovered);
    let (draws, base) = if selected {
        (&definition.hilite_draw[..], 3)
    } else {
        (state.draws, 0)
    };
    if draws.get(base).is_none() || !has_authored_image(&draws[base..]) {
        return Ok(false);
    }
    draw_three_piece(batches, bounds, draws, base, opacity)?;
    Ok(true)
}

#[allow(clippy::cast_precision_loss)]
fn draw_three_piece(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    draws: &[DrawData],
    base: usize,
    opacity: f32,
) -> Result<bool, RenderError> {
    let x = bounds.x as f32;
    let y = bounds.y as f32;
    let width = bounds.width as f32;
    let height = bounds.height as f32;
    let Some(left) = draws.get(base) else {
        return Ok(false);
    };
    let Some(center) = draws.get(base + 1) else {
        return Ok(false);
    };
    let Some(right) = draws.get(base + 2) else {
        return Ok(false);
    };
    let (Some(left_width), Some(right_width), Some(center_width)) = (
        image_width(&left.image),
        image_width(&right.image),
        image_width(&center.image),
    ) else {
        return Ok(false);
    };
    let right_start = x + width - right_width;
    if right_start <= x + left_width || center_width <= 0.0 {
        let _ = push_entry(
            batches,
            draws,
            base,
            [x, y],
            [width * 0.5, height],
            opacity,
        )?;
        let _ = push_entry(
            batches,
            draws,
            base + 2,
            [x + width * 0.5, y],
            [width * 0.5, height],
            opacity,
        )?;
        return Ok(true);
    }
    let mut piece_x = x + left_width;
    while piece_x + center_width <= right_start {
        let _ = push_entry(
            batches,
            draws,
            base + 1,
            [piece_x, y],
            [center_width, height],
            opacity,
        )?;
        piece_x += center_width;
    }
    let _ = push_entry(
        batches,
        draws,
        base,
        [x, y],
        [left_width, height],
        opacity,
    )?;
    let _ = push_entry(
        batches,
        draws,
        base + 2,
        [right_start, y],
        [right_width, height],
        opacity,
    )?;
    Ok(true)
}

/// Draws a progress bar's authored background and bar artwork.
///
/// `W3DGadgetProgressBarImageDraw` selects the active state list (disabled beats
/// hilited beats enabled) and uses indices `0` (left), `1` (right), `2`
/// (center), `6` (bar center), and `5` (bar right). The bar begins ten pixels
/// inside the control and spans `(width - 20) * progress / 100` pixels.
#[allow(clippy::cast_precision_loss)]
pub(super) fn draw_progress(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    definition: &WindowDefinition,
    enabled: bool,
    hovered: bool,
    progress: u8,
    opacity: f32,
) -> Result<bool, RenderError> {
    let state = state_draw(definition, enabled, hovered);
    let (Some(left), Some(right), Some(center)) = (
        state.draws.first(),
        state.draws.get(1),
        state.draws.get(2),
    ) else {
        return Ok(false);
    };
    let (Some(left_width), Some(right_width), Some(center_width)) = (
        image_width(&left.image),
        image_width(&right.image),
        image_width(&center.image),
    ) else {
        return Ok(false);
    };
    let x = bounds.x as f32;
    let y = bounds.y as f32;
    let width = bounds.width as f32;
    let height = bounds.height as f32;
    let left_end = x + left_width;
    let right_start = x + width - right_width;
    if right_start > left_end && center_width > 0.0 {
        let mut piece_x = left_end;
        while piece_x + center_width <= right_start {
            let _ = sprites::push_cached_image(
                batches,
                &center.image,
                [piece_x, y],
                [center_width, height],
                opacity,
            )?;
            piece_x += center_width;
        }
    }
    let _ = sprites::push_cached_image(
        batches,
        &left.image,
        [x, y],
        [left_width, height],
        opacity,
    )?;
    let _ = sprites::push_cached_image(
        batches,
        &right.image,
        [right_start, y],
        [right_width, height],
        opacity,
    )?;

    if let (Some(bar_center), Some(bar_right)) = (state.draws.get(6), state.draws.get(5)) {
        if let Some(bar_width) = image_width(&bar_center.image) {
            if bar_width > 0.0 {
                let bar_span = ((width - 20.0).max(0.0) * f32::from(progress) / 100.0)
                    .min((width - 20.0).max(0.0));
                let pieces = (bar_span / bar_width) as u32;
                let bar_y = y + 5.0;
                let bar_height = (height - 10.0).max(1.0);
                let mut piece_x = x + 10.0;
                for _ in 0..pieces {
                    let _ = sprites::push_cached_image(
                        batches,
                        &bar_center.image,
                        [piece_x, bar_y],
                        [bar_width, bar_height],
                        opacity,
                    )?;
                    piece_x += bar_width;
                }
                let remaining = ((width - 20.0).max(0.0) / bar_width) as u32 - pieces;
                if let Some(right_width) = image_width(&bar_right.image) {
                    for _ in 0..remaining {
                        let _ = sprites::push_cached_image(
                            batches,
                            &bar_right.image,
                            [piece_x, bar_y],
                            [right_width, bar_height],
                            opacity,
                        )?;
                        piece_x += right_width;
                    }
                }
            }
        }
    }
    Ok(true)
}

/// Draws one authored tab-strip image.
///
/// `W3DGadgetTabControlImageDraw` indexes the active state list by tab number
/// (`0..=7`) and uses the same disabled/hilited/enabled precedence as the window
/// background.
pub(super) fn push_tab_image(
    batches: &mut Vec<UiSpriteBatch>,
    definition: &WindowDefinition,
    enabled: bool,
    hovered: bool,
    index: usize,
    position: [f32; 2],
    size: [f32; 2],
    opacity: f32,
) -> Result<bool, RenderError> {
    let state = state_draw(definition, enabled, hovered);
    push_entry(batches, state.draws, index, position, size, opacity)
}
