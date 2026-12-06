//! Named transition group scheduler (current / pending / draw snapshots).
//!
//! Ported from: Core/GameEngine/Source/GameClient/GUI/GameWindowTransitions.cpp

use std::collections::BTreeMap;

use sage_ui::{WindowId, WindowManager};

use super::{
    ControlBarArrowImage, TransitionGroupState, UiTransitionGroupDefinition, UiTransitionVisual,
};

#[derive(Debug, Default)]
pub(crate) struct TransitionHandler {
    pub(super) definitions: BTreeMap<String, UiTransitionGroupDefinition>,
    pub(super) current: Option<TransitionGroupState>,
    pending: Option<TransitionGroupState>,
    pub(super) draw_current: Option<TransitionGroupState>,
    pub(super) draw_secondary: Option<TransitionGroupState>,
    pub(super) visuals: BTreeMap<WindowId, UiTransitionVisual>,
    visibility_changes: Vec<(WindowId, bool)>,
    pub(super) events: Vec<super::UiTransitionEvent>,
}

impl TransitionHandler {
    fn create_group(
        &self,
        name: &str,
        manager: &WindowManager,
        control_bar_arrow_image: Option<&ControlBarArrowImage>,
    ) -> Option<TransitionGroupState> {
        self.definitions
            .get(&name.to_ascii_lowercase())
            .map(|definition| {
                TransitionGroupState::new(definition, manager, control_bar_arrow_image)
            })
    }

    fn collect_visibility_changes(&mut self) {
        if let Some(current) = self.current.as_mut() {
            self.visibility_changes
                .append(&mut current.visibility_changes);
        }
        if let Some(pending) = self.pending.as_mut() {
            self.visibility_changes
                .append(&mut pending.visibility_changes);
        }
    }

    pub(super) fn take_visibility_changes(&mut self) -> Vec<(WindowId, bool)> {
        self.collect_visibility_changes();
        std::mem::take(&mut self.visibility_changes)
    }

    pub(super) fn set_group(
        &mut self,
        name: &str,
        immediate: bool,
        manager: &WindowManager,
        control_bar_arrow_image: Option<&ControlBarArrowImage>,
    ) {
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
            self.current = self.create_group(name, manager, control_bar_arrow_image);
            self.pending = None;
            self.collect_visibility_changes();
            self.rebuild_visuals();
            return;
        }
        let next = self.create_group(name, manager, control_bar_arrow_image);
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

    pub(super) fn reverse_group(
        &mut self,
        name: &str,
        manager: &WindowManager,
        control_bar_arrow_image: Option<&ControlBarArrowImage>,
    ) {
        let key = name.to_ascii_lowercase();
        if !self.definitions.contains_key(&key) {
            return;
        }
        if self
            .current
            .as_ref()
            .is_some_and(|group| group.name.eq_ignore_ascii_case(&key))
        {
            if let Some(current) = self.current.as_mut() {
                current.reverse(manager, false);
            }
            return;
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|group| group.name.eq_ignore_ascii_case(&key))
        {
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
        self.current = self.create_group(name, manager, control_bar_arrow_image);
        if let Some(current) = self.current.as_mut() {
            current.skip();
            current.reverse(manager, true);
        }
        self.pending = None;
        self.collect_visibility_changes();
        self.rebuild_visuals();
    }

    pub(super) fn remove_group(&mut self, name: &str, skip_pending: bool) {
        let key = name.to_ascii_lowercase();
        if self
            .pending
            .as_ref()
            .is_some_and(|group| group.name.eq_ignore_ascii_case(&key))
        {
            if skip_pending {
                if let Some(pending) = self.pending.as_mut() {
                    pending.skip();
                }
                self.collect_visibility_changes();
            }
            self.pending = None;
        }
        if self
            .current
            .as_ref()
            .is_some_and(|group| group.name.eq_ignore_ascii_case(&key))
        {
            if let Some(current) = self.current.as_mut() {
                current.skip();
            }
            self.collect_visibility_changes();
            self.current = self.pending.take();
        }
        self.collect_visibility_changes();
        self.rebuild_visuals();
    }

    pub(super) fn update(&mut self, delta_frames: f32) {
        self.draw_secondary = self.draw_current.take();
        self.draw_current = self.current.clone();
        let finished_fire_once = if let Some(current) = self.current.as_mut() {
            current.update(delta_frames);
            self.visibility_changes
                .append(&mut current.visibility_changes);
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
        if self
            .current
            .as_ref()
            .is_some_and(TransitionGroupState::is_finished)
            && self.pending.is_some()
        {
            self.current = self.pending.take();
        }
        if self.current.is_none() && self.pending.is_some() {
            self.current = self.pending.take();
        }
        if self
            .current
            .as_ref()
            .is_some_and(|group| group.is_finished() && group.direction < 0)
        {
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
            .is_some_and(|(current, secondary)| current.name.eq_ignore_ascii_case(&secondary.name));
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
