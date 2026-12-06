//! Named WND transition groups and frame-driven transition state.

use std::collections::BTreeMap;

use sage_ui::{WindowBounds, WindowId, WindowManager};

use super::GameClientUi;

mod style;
mod effects;
pub use style::{
    UiTransitionEvent, UiTransitionGroupDefinition, UiTransitionStyle, UiTransitionVisual,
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
    main_menu_grow_marker: Option<(WindowId, WindowBounds)>,
    main_menu_grow_source: Option<WindowBounds>,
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
    fn new(definition: &UiTransitionGroupDefinition, manager: &WindowManager) -> Self {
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
                    let main_menu_grow_marker = if definition.style == UiTransitionStyle::MainMenuScaleUp {
                        manager
                            .find_window("MainMenu.wnd:WinGrowMarker")
                            .and_then(|marker| Some((marker, manager.bounds(marker)?)))
                    } else {
                        None
                    };
                    let main_menu_grow_source = if definition.style == UiTransitionStyle::MainMenuScaleUp {
                        manager.bounds(window)
                    } else {
                        None
                    };
                    let valid = valid
                        && (definition.style != UiTransitionStyle::MainMenuScaleUp
                            || main_menu_grow_marker.is_some() && main_menu_grow_source.is_some());
                    WindowTransitionState {
                        window,
                        style: definition.style,
                        frame_delay: definition.frame_delay,
                        frame_length,
                        count_up_target,
                        count_up_step,
                        main_menu_grow_marker,
                        main_menu_grow_source,
                        visual: if definition.frame_delay == 0 && valid {
                            definition.style.visual(0)
                        } else {
                            UiTransitionVisual::default()
                        },
                        started: definition.frame_delay == 0 && valid && transition_visibility_valid,
                        finished: !valid || !transition_visibility_valid,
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
        if from_end || self.windows.iter().all(|window| window.style == UiTransitionStyle::ReverseSound) {
            self.current_frame = self.total_frames() as f32;
        }
        for window in &mut self.windows {
            window.finished = window.style == UiTransitionStyle::CountUp
                && manager.is_hidden(window.window);
        }
    }

    fn skip(&mut self) {
        for window in &mut self.windows {
            if matches!(
                window.style,
                UiTransitionStyle::TextOnFrame | UiTransitionStyle::FullFade
            ) && !window.finished
            {
                self.visibility_changes.push((window.window, self.direction < 0));
            }
            if window.style == UiTransitionStyle::MainMenuScaleUp {
                if let Some((marker, _)) = window.main_menu_grow_marker {
                    if self.direction > 0 {
                        self.visibility_changes.push((window.window, true));
                        self.visibility_changes.push((marker, false));
                    } else {
                        self.visibility_changes.push((marker, true));
                    }
                }
            }
            window.visual = if self.direction > 0 {
                window.style.visual(window.frame_length)
            } else {
                window.style.visual(0)
            };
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
        while if step > 0 { frame <= current } else { frame >= current } {
            for window in &mut self.windows {
                let local = frame - i64::from(window.frame_delay);
                let length = i64::from(window.frame_length);
                if local < 0 || local > length {
                    continue;
                }
                let local_frame = u32::try_from(local).unwrap_or(0);
                window.visual = window.style.visual(local_frame);
                if window.style == UiTransitionStyle::CountUp && local_frame > 0 {
                    if let Some(target) = window.count_up_target {
                        window.visual.count_up_value = Some(
                            window.count_up_step.saturating_mul(local_frame).min(target),
                        );
                    }
                }
                if window.style == UiTransitionStyle::MainMenuScaleUp {
                    if let (Some((marker, target_bounds)), Some(source_bounds)) =
                        (window.main_menu_grow_marker, window.main_menu_grow_source)
                    {
                        if self.direction > 0 && local == 1 {
                            self.visibility_changes.push((window.window, true));
                            self.visibility_changes.push((marker, true));
                        } else if self.direction > 0 && local == length {
                            self.visibility_changes.push((window.window, true));
                            self.visibility_changes.push((marker, false));
                        } else if self.direction < 0 && local <= 0 {
                            self.visibility_changes.push((marker, true));
                        }
                        if local > 0 && local < length {
                            window.visual.main_menu_grow = Some(
                                super::MainMenuGrowVisual {
                                    source_bounds,
                                    target_bounds,
                                    progress: local_frame as f32 / length as f32,
                                },
                            );
                        } else {
                            window.visual.main_menu_grow = None;
                        }
                    }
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

#[derive(Debug, Default)]
pub(super) struct TransitionHandler {
    definitions: BTreeMap<String, UiTransitionGroupDefinition>,
    current: Option<TransitionGroupState>,
    pending: Option<TransitionGroupState>,
    draw_current: Option<TransitionGroupState>,
    draw_secondary: Option<TransitionGroupState>,
    visuals: BTreeMap<WindowId, UiTransitionVisual>,
    visibility_changes: Vec<(WindowId, bool)>,
    events: Vec<UiTransitionEvent>,
}

impl TransitionHandler {
    fn create_group(&self, name: &str, manager: &WindowManager) -> Option<TransitionGroupState> {
        self.definitions
            .get(&name.to_ascii_lowercase())
            .map(|definition| TransitionGroupState::new(definition, manager))
    }

    fn collect_visibility_changes(&mut self) {
        if let Some(current) = self.current.as_mut() {
            self.visibility_changes.append(&mut current.visibility_changes);
        }
        if let Some(pending) = self.pending.as_mut() {
            self.visibility_changes.append(&mut pending.visibility_changes);
        }
    }

    fn take_visibility_changes(&mut self) -> Vec<(WindowId, bool)> {
        self.collect_visibility_changes();
        std::mem::take(&mut self.visibility_changes)
    }

    fn set_group(&mut self, name: &str, immediate: bool, manager: &WindowManager) {
        if !name.is_empty() && !self.definitions.contains_key(&name.to_ascii_lowercase()) {
            return;
        }
        if name.is_empty() && immediate {
            self.current = None;
            self.pending = None;
            self.rebuild_visuals();
            return;
        }
        if immediate && self.current.is_some() {
            if let Some(current) = self.current.as_mut() {
                current.skip();
            }
            self.collect_visibility_changes();
            self.current = self.create_group(name, manager);
            self.pending = None;
            self.collect_visibility_changes();
            self.rebuild_visuals();
            return;
        }
        let next = self.create_group(name, manager);
        if let Some(current) = self.current.as_mut() {
            if !current.fire_once && current.direction > 0 {
                current.reverse(manager, false);
            }
            self.pending = next;
            self.collect_visibility_changes();
            return;
        }
        self.current = next;
        self.collect_visibility_changes();
        self.rebuild_visuals();
    }

    fn reverse_group(&mut self, name: &str, manager: &WindowManager) {
        let key = name.to_ascii_lowercase();
        if !self.definitions.contains_key(&key) {
            return;
        }
        if self.current.as_ref().is_some_and(|group| group.name.eq_ignore_ascii_case(&key)) {
            if let Some(current) = self.current.as_mut() {
                current.reverse(manager, false);
            }
            return;
        }
        if self.pending.as_ref().is_some_and(|group| group.name.eq_ignore_ascii_case(&key)) {
            self.pending = None;
            return;
        }
        if let Some(current) = self.current.as_mut() {
            current.skip();
        }
        if let Some(pending) = self.pending.as_mut() {
            pending.skip();
        }
        self.collect_visibility_changes();
        self.current = self.create_group(name, manager);
        if let Some(current) = self.current.as_mut() {
            current.skip();
            current.reverse(manager, true);
        }
        self.pending = None;
        self.collect_visibility_changes();
        self.rebuild_visuals();
    }

    fn remove_group(&mut self, name: &str, skip_pending: bool) {
        let key = name.to_ascii_lowercase();
        if self.pending.as_ref().is_some_and(|group| group.name.eq_ignore_ascii_case(&key)) {
            if skip_pending {
                if let Some(pending) = self.pending.as_mut() {
                    pending.skip();
                }
                self.collect_visibility_changes();
            }
            self.pending = None;
        }
        if self.current.as_ref().is_some_and(|group| group.name.eq_ignore_ascii_case(&key)) {
            if let Some(current) = self.current.as_mut() {
                current.skip();
            }
            self.collect_visibility_changes();
            self.current = self.pending.take();
        }
        self.collect_visibility_changes();
        self.rebuild_visuals();
    }

    fn update(&mut self, delta_frames: f32) {
        self.draw_secondary = self.draw_current.take();
        self.draw_current = self.current.clone();
        let finished_fire_once = if let Some(current) = self.current.as_mut() {
            current.update(delta_frames);
            self.visibility_changes.append(&mut current.visibility_changes);
            self.events.append(&mut current.events);
            current.is_finished() && current.fire_once
        } else {
            false
        };
        // The native handler keeps a pointer to the current group for drawing.
        // Refresh this snapshot after updating so a completed FireOnce group still
        // presents its true final frame after the runtime clears the current group.
        if self.current.is_some() {
            self.draw_current = self.current.clone();
        }
        if finished_fire_once {
            self.current = None;
        }
        if self.current.as_ref().is_some_and(TransitionGroupState::is_finished)
            && self.pending.is_some()
        {
            self.current = self.pending.take();
        }
        if self.current.is_none() && self.pending.is_some() {
            self.current = self.pending.take();
        }
        if self.current.as_ref().is_some_and(|group| {
            group.is_finished() && group.direction < 0
        }) {
            self.current = None;
        }
        self.rebuild_visuals();
    }


    fn rebuild_visuals(&mut self) {
        self.visuals.clear();
        if let Some(group) = self.draw_current.as_ref() {
            group.append_visuals(&mut self.visuals);
        }
        let secondary_is_same_group = self
            .draw_current
            .as_ref()
            .zip(self.draw_secondary.as_ref())
            .is_some_and(|(current, secondary)| {
                current.name.eq_ignore_ascii_case(&secondary.name)
            });
        if !secondary_is_same_group {
            if let Some(group) = self.draw_secondary.as_ref() {
                group.append_visuals(&mut self.visuals);
            }
        }
        if let Some(group) = self.current.as_ref() {
            group.append_visuals(&mut self.visuals);
        }
    }
}

impl GameClientUi {
    /// Registers a reusable WND transition group.
    pub fn register_transition_group(&mut self, definition: UiTransitionGroupDefinition) {
        self.transitions
            .definitions
            .insert(definition.name.to_ascii_lowercase(), definition);
    }

    fn apply_transition_visibility_changes(&mut self) {
        for (window, hidden) in self.transitions.take_visibility_changes() {
            if let Err(failure) = self.windows.set_hidden(window, hidden) {
                tracing::warn!(window = window.get(), %failure, "Could not apply transition window visibility");
            }
        }
    }

    /// Starts a named group or queues it behind the active group.
    pub fn set_transition_group(&mut self, name: &str, immediate: bool) {
        self.transitions.set_group(name, immediate, &self.windows);
        self.apply_transition_visibility_changes();
    }

    /// Reverses the active group, cancels a pending group, or replays a group in reverse.
    pub fn reverse_transition_group(&mut self, name: &str) {
        self.transitions.reverse_group(name, &self.windows);
        self.apply_transition_visibility_changes();
    }

    /// Removes a current or pending transition group.
    pub fn remove_transition_group(&mut self, name: &str, skip_pending: bool) {
        self.transitions.remove_group(name, skip_pending);
        self.apply_transition_visibility_changes();
    }

    /// Advances active transitions by a count of 30-Hz logical UI frames.
    pub fn advance_transitions(&mut self, delta_frames: f32) {
        self.transitions.update(delta_frames);
        self.apply_transition_visibility_changes();
    }

    /// Returns the active transition visual for a window, if one is running.
    #[must_use]
    pub fn transition_visual(&self, window: WindowId) -> Option<UiTransitionVisual> {
        self.transitions.visuals.get(&window).copied()
    }

    /// Returns the active full-screen fade alpha in the inclusive range 0..=1.
    #[must_use]

    /// Returns the number of registered transition groups.
    #[must_use]
    pub fn transition_group_count(&self) -> usize {
        self.transitions.definitions.len()
    }

    /// Returns whether a named transition group was registered from the mounted INI assets.
    #[must_use]
    pub fn has_transition_group(&self, name: &str) -> bool {
        self.transitions
            .definitions
            .contains_key(&name.to_ascii_lowercase())
    }
}
