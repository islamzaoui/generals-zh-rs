//! Native `ControlBarArrow` transition geometry and frame interpolation.

use sage_ui::{WindowBounds, WindowManager};

use super::{ControlBarArrowImage, ControlBarArrowVisual};

/// Geometry captured from `ControlBar.wnd:ButtonGeneral` when the group starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Geometry {
    x: i32,
    start_y: i32,
    width: i32,
    height: i32,
    increment_y: i32,
}

/// Resolves the active scheme's arrow image against the live `ControlBar` button rectangle.
pub(super) fn resolve(
    manager: &WindowManager,
    image: Option<&ControlBarArrowImage>,
) -> Option<Geometry> {
    let image = image?;
    let button = manager.find_window("ControlBar.wnd:ButtonGeneral")?;
    let bounds = manager.bounds(button)?;
    let width = i32::try_from(image.width).ok()?;
    let height = i32::try_from(image.height).ok()?;
    if width == 0 || height == 0 {
        return None;
    }

    Some(Geometry {
        x: bounds
            .x
            .saturating_add(bounds.width / 2)
            .saturating_sub(width / 2),
        start_y: 20_i32.saturating_sub(height),
        width,
        height,
        // ControlBarArrowTransition::init assigns `screenPos.y * m_percent`
        // (m_percent = 1 / CONTROLBARARROWTRANSITION_BEGIN_FADE) to an ICoord2D,
        // so the increment truncates to an integer before each draw.
        increment_y: bounds.y / 16,
    })
}

/// Applies one of the 23 drawable frames (0 through 22) to a transition visual.
#[allow(clippy::cast_possible_wrap, clippy::cast_precision_loss)]
pub(super) fn visual(geometry: Geometry, frame: u32) -> ControlBarArrowVisual {
    let frame = frame.min(22);
    let travel_frame = frame.min(15);
    let y = geometry
        .start_y
        .saturating_add(geometry.increment_y.saturating_mul(travel_frame as i32));
    let alpha = if frame <= 16 {
        1.0
    } else {
        1.0 - (frame - 16) as f32 / 6.0
    };

    ControlBarArrowVisual {
        bounds: WindowBounds {
            x: geometry.x,
            y,
            width: geometry.width,
            height: geometry.height,
        },
        alpha: alpha.clamp(0.0, 1.0),
    }
}
