//! Named WND transition groups and frame-driven transition state.

use std::collections::BTreeMap;

use sage_ui::{WindowBounds, WindowId, WindowManager};

use super::GameClientUi;

/// A transition style name supported by the pinned GameWindowTransitions handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiTransitionStyle {
    /// Short flash/highlight sequence.
    Flash,
    /// Button gradient flash sequence.
    ButtonFlash,
    /// Window fade-in sequence.
    WindowFade,
    /// Window scale-up sequence.
    WindowScaleUp,
    /// Main Menu scale-up through its grow-marker window.
    MainMenuScaleUp,
    /// Character-by-character text reveal.
    TextType,
    /// Screen fade.
    ScreenFade,
    /// Numeric count-up text.
    CountUp,
    /// Full-screen fade overlay.
    FullFade,
    /// Reveal text on a specific frame.
    TextOnFrame,
    /// Main Menu medium scale-up.
    MainMenuMediumScaleUp,
    /// Main Menu small scale-down.
    MainMenuSmallScaleDown,
    /// Control-bar arrow animation.
    ControlBarArrow,
    /// Score scale-up.
    ScoreScaleUp,
    /// Reverse sound cue.
    ReverseSound,
}

impl UiTransitionStyle {
    /// Resolves a style token from the WindowTransitions INI files.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let normalized = name
            .chars()
            .filter(|character| character.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_uppercase();
        Some(match normalized.as_str() {
            "FLASH" => Self::Flash,
            "BUTTONFLASH" => Self::ButtonFlash,
            "WINFADE" => Self::WindowFade,
            "WINSCALEUP" => Self::WindowScaleUp,
            "MAINMENUSCALEUP" => Self::MainMenuScaleUp,
            "TYPETEXT" => Self::TextType,
            "SCREENFADE" => Self::ScreenFade,
            "COUNTUP" => Self::CountUp,
            "FULLFADE" => Self::FullFade,
            "TEXTONFRAME" => Self::TextOnFrame,
            "MAINMENUMEDIUMSCALEUP" => Self::MainMenuMediumScaleUp,
            "MAINMENUSMALLSCALEDOWN" => Self::MainMenuSmallScaleDown,
            "CONTROLBARARROW" => Self::ControlBarArrow,
            "SCORESCALEUP" => Self::ScoreScaleUp,
            "REVERSESOUND" => Self::ReverseSound,
            _ => return None,
        })
    }

    /// Returns the authored frame length from GameWindowTransitions.h.
    #[must_use]
    pub const fn frame_length(self) -> u32 {
        match self {
            Self::Flash => 8,
            Self::ButtonFlash => 15,
            Self::WindowFade => 10,
            Self::WindowScaleUp | Self::ScoreScaleUp => 6,
            Self::MainMenuScaleUp => 5,
            Self::TextType | Self::ScreenFade | Self::CountUp => 30,
            Self::FullFade => 10,
            Self::TextOnFrame => 1,
            Self::MainMenuMediumScaleUp => 3,
            Self::MainMenuSmallScaleDown => 6,
            Self::ControlBarArrow => 22,
            Self::ReverseSound => 2,
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn visual(self, frame: u32) -> UiTransitionVisual {
        let progress = frame as f32 / self.frame_length().max(1) as f32;
        let progress = progress.clamp(0.0, 1.0);
        match self {
            Self::WindowFade | Self::ScreenFade | Self::FullFade => UiTransitionVisual {
                opacity: progress,
                scale: 1.0,
            },
            Self::WindowScaleUp
            | Self::MainMenuScaleUp
            | Self::MainMenuMediumScaleUp
            | Self::ScoreScaleUp => UiTransitionVisual {
                opacity: 1.0,
                scale: 0.2 + 0.8 * progress,
            },
            Self::MainMenuSmallScaleDown => UiTransitionVisual {
                opacity: 1.0,
                scale: 1.0 - 0.35 * progress,
            },
            Self::Flash | Self::ButtonFlash => UiTransitionVisual::default(),
            Self::TextType
            | Self::CountUp
            | Self::TextOnFrame
            | Self::ControlBarArrow
            | Self::ReverseSound => UiTransitionVisual::default(),
        }
    }
}

/// Visual transform applied to one retained window while a transition is active.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiTransitionVisual {
    /// Window content opacity multiplier in the inclusive range 0..=1.
    pub opacity: f32,
    /// Uniform scale around the window center.
    pub scale: f32,
}

impl Default for UiTransitionVisual {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            scale: 1.0,
        }
    }
}

impl UiTransitionVisual {
    /// Applies the transition scale around the center of the supplied WND rectangle.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn transform_bounds(self, bounds: WindowBounds) -> WindowBounds {
        if (self.scale - 1.0).abs() <= f32::EPSILON {
            return bounds;
        }
        let scale = self.scale.clamp(0.0, 4.0);
        let width = (bounds.width as f32 * scale).round() as i32;
        let height = (bounds.height as f32 * scale).round() as i32;
        WindowBounds {
            x: bounds.x.saturating_add((bounds.width - width) / 2),
            y: bounds.y.saturating_add((bounds.height - height) / 2),
            width: width.max(1),
            height: height.max(1),
        }
    }
}

/// One WND reference inside a named transition group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiTransitionWindowDefinition {
    /// Case-insensitive retained WND name.
    pub window_name: String,
    /// Style used to animate the named window.
    pub style: UiTransitionStyle,
    /// Number of group frames before this window begins.
    pub frame_delay: u32,
}

/// A reusable named transition group from Data/INI/WindowTransitions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiTransitionGroupDefinition {
    /// Case-insensitive group name.
    pub name: String,
    /// Whether a completed group clears itself instead of remaining current.
    pub fire_once: bool,
    /// Window transitions in file order.
    pub windows: Vec<UiTransitionWindowDefinition>,
}

#[derive(Debug, Clone)]
struct WindowTransitionState {
    window: WindowId,
    style: UiTransitionStyle,
    frame_delay: u32,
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
}

impl TransitionGroupState {
    fn new(definition: &UiTransitionGroupDefinition, manager: &WindowManager) -> Self {
        let windows = definition
            .windows
            .iter()
            .filter_map(|definition| {
                manager.find_window(&definition.window_name).map(|window| WindowTransitionState {
                    window,
                    style: definition.style,
                    frame_delay: definition.frame_delay,
                    visual: if definition.frame_delay == 0 {
                        definition.style.visual(0)
                    } else {
                        UiTransitionVisual::default()
                    },
                    started: definition.frame_delay == 0,
                    finished: false,
                })
            })
            .collect();
        Self {
            name: definition.name.clone(),
            fire_once: definition.fire_once,
            windows,
            current_frame: 0.0,
            direction: 1,
        }
    }

    fn total_frames(&self) -> u32 {
        self.windows
            .iter()
            .map(|window| window.frame_delay.saturating_add(window.style.frame_length()))
            .max()
            .unwrap_or(0)
    }

    fn is_finished(&self) -> bool {
        self.windows.iter().all(|window| window.finished)
    }

    #[allow(clippy::cast_precision_loss)]
    fn reverse(&mut self) {
        self.direction = -1;
        self.current_frame = self.total_frames() as f32;
        for window in &mut self.windows {
            window.finished = false;
        }
    }

    fn skip(&mut self) {
        for window in &mut self.windows {
            window.visual = if self.direction > 0 {
                window.style.visual(window.style.frame_length())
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
                let length = i64::from(window.style.frame_length());
                if local < 0 || local > length {
                    continue;
                }
                window.visual = window.style.visual(u32::try_from(local).unwrap_or(0));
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
            if window.started {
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
}

impl TransitionHandler {
    fn create_group(&self, name: &str, manager: &WindowManager) -> Option<TransitionGroupState> {
        self.definitions
            .get(&name.to_ascii_lowercase())
            .map(|definition| TransitionGroupState::new(definition, manager))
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
            self.current = self.create_group(name, manager);
            self.pending = None;
            self.rebuild_visuals();
            return;
        }
        let next = self.create_group(name, manager);
        if let Some(current) = self.current.as_mut() {
            if !current.fire_once && current.direction > 0 {
                current.reverse();
            }
            self.pending = next;
            return;
        }
        self.current = next;
        self.rebuild_visuals();
    }

    fn reverse_group(&mut self, name: &str, manager: &WindowManager) {
        let key = name.to_ascii_lowercase();
        if !self.definitions.contains_key(&key) {
            return;
        }
        if self.current.as_ref().is_some_and(|group| group.name.eq_ignore_ascii_case(&key)) {
            if let Some(current) = self.current.as_mut() {
                current.reverse();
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
        self.current = self.create_group(name, manager);
        if let Some(current) = self.current.as_mut() {
            current.skip();
            current.reverse();
        }
        self.pending = None;
        self.rebuild_visuals();
    }

    fn remove_group(&mut self, name: &str, skip_pending: bool) {
        let key = name.to_ascii_lowercase();
        if self.pending.as_ref().is_some_and(|group| group.name.eq_ignore_ascii_case(&key)) {
            if skip_pending {
                if let Some(pending) = self.pending.as_mut() {
                    pending.skip();
                }
            }
            self.pending = None;
        }
        if self.current.as_ref().is_some_and(|group| group.name.eq_ignore_ascii_case(&key)) {
            if let Some(current) = self.current.as_mut() {
                current.skip();
            }
            self.current = self.pending.take();
        }
        self.rebuild_visuals();
    }

    fn update(&mut self, delta_frames: f32) {
        self.draw_secondary = self.draw_current.take();
        self.draw_current = self.current.clone();
        let finished_fire_once = if let Some(current) = self.current.as_mut() {
            current.update(delta_frames);
            current.is_finished() && current.fire_once
        } else {
            false
        };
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
        if let Some(group) = self.draw_secondary.as_ref() {
            group.append_visuals(&mut self.visuals);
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

    /// Starts a named group or queues it behind the active group.
    pub fn set_transition_group(&mut self, name: &str, immediate: bool) {
        self.transitions.set_group(name, immediate, &self.windows);
    }

    /// Reverses the active group, cancels a pending group, or replays a group in reverse.
    pub fn reverse_transition_group(&mut self, name: &str) {
        self.transitions.reverse_group(name, &self.windows);
    }

    /// Removes a current or pending transition group.
    pub fn remove_transition_group(&mut self, name: &str, skip_pending: bool) {
        self.transitions.remove_group(name, skip_pending);
    }

    /// Advances active transitions by a count of 30-Hz logical UI frames.
    pub fn advance_transitions(&mut self, delta_frames: f32) {
        self.transitions.update(delta_frames);
    }

    /// Returns the active transition visual for a window, if one is running.
    #[must_use]
    pub fn transition_visual(&self, window: WindowId) -> Option<UiTransitionVisual> {
        self.transitions.visuals.get(&window).copied()
    }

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
