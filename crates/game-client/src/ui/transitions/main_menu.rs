//! Main Menu grow-marker and sibling-window image transitions.

use sage_ui::{WindowBounds, WindowId, WindowManager};

use super::{MainMenuGrowVisual, UiTransitionStyle, WindowTransitionState};

/// Resolves the companion window and source/destination geometry for a Main Menu transition.
pub(super) fn resolve(
    style: UiTransitionStyle,
    source_name: &str,
    source: WindowId,
    manager: &WindowManager,
    visibility_changes: &mut Vec<(WindowId, bool)>,
) -> (Option<(WindowId, WindowBounds)>, Option<WindowBounds>, bool) {
    let target_name = match style {
        UiTransitionStyle::MainMenuScaleUp => Some("MainMenu.wnd:WinGrowMarker".to_owned()),
        UiTransitionStyle::MainMenuMediumScaleUp => Some(format!("{source_name}Medium")),
        UiTransitionStyle::MainMenuSmallScaleDown => Some(format!("{source_name}Small")),
        _ => None,
    };
    let target = target_name
        .and_then(|name| manager.find_window(&name))
        .and_then(|id| manager.bounds(id).map(|bounds| (id, bounds)));
    let is_image_style = is_image_style(style);
    let source_bounds = is_image_style.then(|| manager.bounds(source)).flatten();

    if matches!(
        style,
        UiTransitionStyle::MainMenuScaleUp
            | UiTransitionStyle::MainMenuMediumScaleUp
            | UiTransitionStyle::MainMenuSmallScaleDown
    ) {
        // Every Main Menu image transition calls update(START) during init() with
        // m_isForward = FALSE, and each START case hides the grow/sibling window.
        if let Some((target, _)) = target {
            visibility_changes.push((target, true));
        }
    }

    let valid = !is_image_style || target.is_some() && source_bounds.is_some();
    (target, source_bounds, valid)
}

/// Applies the visibility endpoint state when a group is skipped rather than animated.
pub(super) fn skip(
    window: &WindowTransitionState,
    direction: i8,
    visibility_changes: &mut Vec<(WindowId, bool)>,
) {
    let Some((target, _)) = window.main_menu_grow_target else {
        return;
    };
    match (window.style, direction > 0) {
        (
            UiTransitionStyle::MainMenuScaleUp
            | UiTransitionStyle::MainMenuMediumScaleUp
            | UiTransitionStyle::MainMenuSmallScaleDown,
            true,
        ) => {
            visibility_changes.push((window.window, true));
            visibility_changes.push((target, false));
        }
        (UiTransitionStyle::MainMenuScaleUp, false) => {
            visibility_changes.push((target, true));
        }
        (
            UiTransitionStyle::MainMenuMediumScaleUp | UiTransitionStyle::MainMenuSmallScaleDown,
            false,
        ) => {
            visibility_changes.push((window.window, false));
            visibility_changes.push((target, true));
        }
        _ => {}
    }
}

/// Advances the interpolated image overlay and its source/target visibility.
#[allow(clippy::cast_precision_loss)]
pub(super) fn update(
    window: &mut WindowTransitionState,
    local: i64,
    length: i64,
    local_frame: u32,
    direction: i8,
    visibility_changes: &mut Vec<(WindowId, bool)>,
) {
    if !is_image_style(window.style) {
        return;
    }
    let (Some((target, target_bounds)), Some(source_bounds)) =
        (window.main_menu_grow_target, window.main_menu_grow_source)
    else {
        window.visual.main_menu_grow = None;
        return;
    };

    let marker_style = window.style == UiTransitionStyle::MainMenuScaleUp;
    if direction > 0 && local == 1 {
        visibility_changes.push((window.window, true));
        visibility_changes.push((target, true));
    } else if direction > 0 && local == length {
        visibility_changes.push((window.window, true));
        visibility_changes.push((target, false));
    } else if direction < 0 && local == length - 1 {
        visibility_changes.push((window.window, true));
        visibility_changes.push((target, true));
    } else if direction < 0 && local <= 0 {
        visibility_changes.push((target, true));
        if !marker_style {
            visibility_changes.push((window.window, false));
        }
    }

    window.visual.main_menu_grow = if local > 0 && local < length {
        Some(MainMenuGrowVisual {
            source_bounds,
            target_bounds,
            progress: local_frame as f32 / length as f32,
            centered: !marker_style,
            disabled_art: marker_style,
        })
    } else {
        None
    };
}

fn is_image_style(style: UiTransitionStyle) -> bool {
    matches!(
        style,
        UiTransitionStyle::MainMenuScaleUp
            | UiTransitionStyle::MainMenuMediumScaleUp
            | UiTransitionStyle::MainMenuSmallScaleDown
    )
}
