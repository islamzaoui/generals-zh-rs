//! Named WND transition groups and frame-driven transition state.
//!
//! Ported from: Core/GameEngine/Source/GameClient/GUI/GameWindowTransitions.cpp
//! Ported from: Core/GameEngine/Source/GameClient/GUI/GameWindowTransitionsStyles.cpp

use std::collections::BTreeMap;

use sage_ui::{WindowBounds, WindowId, WindowManager};

use super::GameClientUi;

mod api;
mod control_bar_arrow;
mod effects;
mod handler;
mod main_menu;
mod style;
pub(crate) use handler::TransitionHandler;
pub use style::{
    ControlBarArrowImage, ControlBarArrowVisual, MainMenuGrowVisual, UiTransitionEvent,
    UiTransitionGroupDefinition, UiTransitionStyle, UiTransitionVisual,
    UiTransitionWindowDefinition,
};

#[derive(Debug, Clone)]
struct WindowTransitionState {
    window: WindowId,
    style: UiTransitionStyle,
    frame_delay: u32,
    frame_length: u32,
    count_up_target: Option<u32>,
    count_up_step: u32,
    /// `CountUpTransition::m_currentValue`: a running accumulator, not a
    /// function of the frame, so reverse playback continues to add `m_countState`.
    count_up_current: u32,
    main_menu_grow_target: Option<(WindowId, WindowBounds)>,
    main_menu_grow_source: Option<WindowBounds>,
    control_bar_arrow: Option<control_bar_arrow::Geometry>,
    visual: UiTransitionVisual,
    started: bool,
    finished: bool,
}

#[derive(Debug, Clone)]
struct TransitionGroupState {
    name: String,
    fire_once: bool,
    windows: Vec<WindowTransitionState>,
    current_frame: f32,
    direction: i8,
    visibility_changes: Vec<(WindowId, bool)>,
    events: Vec<UiTransitionEvent>,
}

impl TransitionGroupState {
    fn new(
        definition: &UiTransitionGroupDefinition,
        manager: &WindowManager,
        control_bar_arrow_image: Option<&ControlBarArrowImage>,
    ) -> Self {
        let mut visibility_changes = Vec::new();
        let windows = definition
            .windows
            .iter()
            .filter_map(|definition| {
                manager.find_window(&definition.window_name).map(|window| {
                    let label = manager
                        .gadget(window)
                        .map(|gadget| gadget.label())
                        .filter(|text| !text.is_empty())
                        .or_else(|| {
                            manager
                                .window(window)
                                .map(|window| window.definition().text_label.as_str())
                        })
                        .unwrap_or_default();
                    let transition_visibility_valid = effects::visibility_valid(
                        definition.style,
                        window,
                        manager,
                        &mut visibility_changes,
                    );
                    let (frame_length, count_up_target, count_up_step, valid) =
                        match definition.style {
                            UiTransitionStyle::TextType => (
                                u32::try_from(label.chars().take(30).count().max(1)).unwrap_or(30),
                                None,
                                1,
                                true,
                            ),
                            UiTransitionStyle::CountUp => {
                                if let Ok(target) = label.trim().parse::<u32>() {
                                    let (step, frames) = if target < 30 {
                                        (1, target.max(1))
                                    } else if target / 100 < 30 {
                                        (100, (target / 100).max(1))
                                    } else {
                                        (1000, (target / 1000).clamp(1, 30))
                                    };
                                    (frames.min(30), Some(target), step, true)
                                } else {
                                    (1, None, 1, false)
                                }
                            }
                            _ => (definition.style.frame_length(), None, 1, true),
                        };
                    let (main_menu_grow_target, main_menu_grow_source, grow_valid) =
                        main_menu::resolve(
                            definition.style,
                            &definition.window_name,
                            window,
                            manager,
                            &mut visibility_changes,
                        );
                    let control_bar_arrow =
                        if definition.style == UiTransitionStyle::ControlBarArrow {
                            control_bar_arrow::resolve(manager, control_bar_arrow_image)
                        } else {
                            None
                        };
                    let valid = valid
                        && grow_valid
                        && (definition.style != UiTransitionStyle::ControlBarArrow
                            || control_bar_arrow.is_some());
                    WindowTransitionState {
                        window,
                        style: definition.style,
                        frame_delay: definition.frame_delay,
                        frame_length,
                        count_up_target,
                        count_up_step,
                        count_up_current: 0,
                        main_menu_grow_target,
                        main_menu_grow_source,
                        control_bar_arrow,
                        visual: if definition.frame_delay == 0 && valid {
                            let mut visual = definition.style.visual(0);
                            if definition.style == UiTransitionStyle::ControlBarArrow {
                                visual.control_bar_arrow = control_bar_arrow
                                    .map(|geometry| control_bar_arrow::visual(geometry, 0));
                            }
                            visual
                        } else {
                            UiTransitionVisual::default()
                        },
                        started: definition.frame_delay == 0
                            && valid
                            && transition_visibility_valid,
                        // ReverseSoundTransition::init always sets m_isFinished = TRUE, so a
                        // forward group is complete before its first update.
                        finished: !valid
                            || !transition_visibility_valid
                            || definition.style == UiTransitionStyle::ReverseSound,
                    }
                })
            })
            .collect();
        Self {
            name: definition.name.clone(),
            fire_once: definition.fire_once,
            windows,
            current_frame: 0.0,
            direction: 1,
            visibility_changes,
            events: Vec::new(),
        }
    }

    fn total_frames(&self) -> u32 {
        self.windows
            .iter()
            .map(|window| window.frame_delay.saturating_add(window.frame_length))
            .max()
            .unwrap_or(0)
    }

    fn is_finished(&self) -> bool {
        self.windows.iter().all(|window| window.finished)
    }

    #[allow(clippy::cast_precision_loss)]
    fn reverse(&mut self, manager: &WindowManager, from_end: bool) {
        self.direction = -1;
        if from_end
            || self
                .windows
                .iter()
                .all(|window| window.style == UiTransitionStyle::ReverseSound)
        {
            self.current_frame = self.total_frames() as f32;
        }
        for window in &mut self.windows {
            window.finished =
                window.style == UiTransitionStyle::CountUp && manager.is_hidden(window.window);
        }
    }

    fn skip(&mut self) {
        for window in &mut self.windows {
            if matches!(
                window.style,
                UiTransitionStyle::TextOnFrame | UiTransitionStyle::FullFade
            ) && !window.finished
            {
                self.visibility_changes
                    .push((window.window, self.direction < 0));
            }
            main_menu::skip(window, self.direction, &mut self.visibility_changes);
            window.visual = if self.direction > 0 {
                window.style.visual(window.frame_length)
            } else {
                window.style.visual(0)
            };
            if window.style == UiTransitionStyle::ControlBarArrow {
                let frame = if self.direction > 0 {
                    window.frame_length
                } else {
                    0
                };
                window.visual.control_bar_arrow = window
                    .control_bar_arrow
                    .map(|geometry| control_bar_arrow::visual(geometry, frame));
            }
            window.started = true;
            window.finished = true;
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
    #[allow(clippy::cast_precision_loss)]
    fn update(&mut self, delta_frames: f32) {
        if !delta_frames.is_finite() || delta_frames <= 0.0 || self.is_finished() {
            return;
        }
        let previous = self.current_frame.floor() as i64;
        let upper = self.total_frames() as f32;
        let signed_delta = if self.direction > 0 {
            delta_frames
        } else {
            -delta_frames
        };
        self.current_frame = (self.current_frame + signed_delta).clamp(0.0, upper);
        let current = self.current_frame.floor() as i64;
        if current == previous {
            return;
        }
        let step: i64 = if current > previous { 1 } else { -1 };
        let mut frame = previous + step;
        while if step > 0 {
            frame <= current
        } else {
            frame >= current
        } {
            for window in &mut self.windows {
                let local = frame - i64::from(window.frame_delay);
                let length = i64::from(window.frame_length);
                if local < 0 || local > length {
                    continue;
                }
                let local_frame = u32::try_from(local).unwrap_or(0);
                window.visual = window.style.visual_for(local_frame, self.direction < 0);
                if window.style == UiTransitionStyle::CountUp {
                    if local == 0 {
                        // COUNTUPTRANSITION_START on a reversed transition formats "0".
                        window.count_up_current = 0;
                    } else if local < length {
                        // Every intermediate frame adds m_countState in *both*
                        // directions, then clamps to m_intValue.
                        if let Some(target) = window.count_up_target {
                            window.count_up_current = window
                                .count_up_current
                                .saturating_add(window.count_up_step)
                                .min(target);
                            window.visual.count_up_value = Some(window.count_up_current);
                        }
                    } else if local == length {
                        // `frame == m_frameLength` restores the authored full text.
                        window.visual.count_up_value = window.count_up_target;
                    }
                }
                main_menu::update(
                    window,
                    local,
                    length,
                    local_frame,
                    self.direction,
                    &mut self.visibility_changes,
                );
                if window.style == UiTransitionStyle::ControlBarArrow {
                    let frame = local_frame;
                    window.visual.control_bar_arrow = window
                        .control_bar_arrow
                        .map(|geometry| control_bar_arrow::visual(geometry, frame));
                }
                if let Some(event) = effects::event_for_frame(
                    window.style,
                    self.direction,
                    local_frame,
                    window.frame_length,
                ) {
                    self.events.push(event);
                }
                if window.style == UiTransitionStyle::CountUp && self.direction < 0 && local <= 0 {
                    self.visibility_changes.push((window.window, true));
                }
                if window.style == UiTransitionStyle::TextOnFrame
                    && ((self.direction > 0 && local >= length)
                        || (self.direction < 0 && local <= 0))
                {
                    self.visibility_changes
                        .push((window.window, self.direction < 0));
                }
                if window.style == UiTransitionStyle::FullFade {
                    let midpoint = length / 2;
                    let crossing_visibility = if self.direction > 0 {
                        local == midpoint || local == length
                    } else {
                        local == midpoint || local == 0
                    };
                    if crossing_visibility {
                        self.visibility_changes
                            .push((window.window, self.direction < 0));
                    }
                }
                window.started = true;
                if self.direction > 0 && local >= length {
                    window.finished = true;
                } else if self.direction < 0 && local <= 0 {
                    window.finished = true;
                }
            }
            if self.is_finished() {
                break;
            }
            frame += step;
        }
    }

    fn append_visuals(&self, visuals: &mut BTreeMap<WindowId, UiTransitionVisual>) {
        for window in &self.windows {
            if window.started && !window.finished {
                visuals.insert(window.window, window.visual);
            }
        }
    }
}
