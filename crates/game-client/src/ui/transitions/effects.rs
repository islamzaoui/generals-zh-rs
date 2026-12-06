//! Transition-only audio and presentation side effects.
//!
//! Ported from: Core/GameEngine/Source/GameClient/GUI/GameWindowTransitionsStyles.cpp

use super::{
    GameClientUi, TransitionGroupState, TransitionHandler, UiTransitionEvent, UiTransitionStyle,
    WindowId, WindowManager,
};

pub(super) fn visibility_valid(
    style: UiTransitionStyle,
    window: WindowId,
    manager: &WindowManager,
    changes: &mut Vec<(WindowId, bool)>,
) -> bool {
    match style {
        UiTransitionStyle::TextOnFrame | UiTransitionStyle::CountUp if manager.is_hidden(window) => false,
        UiTransitionStyle::TextOnFrame | UiTransitionStyle::FullFade => {
            changes.push((window, true));
            true
        }
        _ => true,
    }
}

pub(super) fn event_for_frame(
    style: UiTransitionStyle,
    direction: i8,
    frame: u32,
    frame_length: u32,
) -> Option<UiTransitionEvent> {
    match (style, direction, frame) {
        (UiTransitionStyle::CountUp, _, frame)
            if frame > 0 && frame < frame_length =>
        {
            Some(UiTransitionEvent::PlaySound("GUIScoreScreenTick"))
        }
        (UiTransitionStyle::ReverseSound, -1, 1) => {
            Some(UiTransitionEvent::PlaySound("GUITransitionFade"))
        }
        // TextTypeTransition::update plays GUITypeText on every frame strictly
        // between TEXTTYPETRANSITION_START and m_frameLength, in both directions.
        (UiTransitionStyle::TextType, _, frame)
            if frame > 0 && frame < frame_length =>
        {
            Some(UiTransitionEvent::PlaySound("GUITypeText"))
        }
        (UiTransitionStyle::Flash, 1, 1) => {
            Some(UiTransitionEvent::PlaySound("GUIBoarderFadeIn"))
        }
        (UiTransitionStyle::WindowScaleUp, 1, 1)
        | (UiTransitionStyle::MainMenuMediumScaleUp, 1, 1) => {
            Some(UiTransitionEvent::PlaySound("GUILogoMouseOver"))
        }
        // MainMenuScaleUpTransition::update plays GUILogoSelect on frame 1
        // regardless of m_isForward, so the reverse pass emits it as well.
        (UiTransitionStyle::MainMenuScaleUp, _, 1) => {
            Some(UiTransitionEvent::PlaySound("GUILogoSelect"))
        }
        (UiTransitionStyle::ScoreScaleUp, 1, 1) => {
            Some(UiTransitionEvent::PlaySound("GUIScoreScreenPictures"))
        }
        _ => None,
    }
}

impl TransitionGroupState {
    pub(super) fn screen_fade_alpha(&self) -> f32 {
        self.windows
            .iter()
            .filter(|window| window.started && window.style == UiTransitionStyle::ScreenFade)
            .map(|window| window.visual.screen_fade_alpha)
            .fold(0.0, f32::max)
    }
}

impl TransitionHandler {
    pub(super) fn take_events(&mut self) -> Vec<UiTransitionEvent> {
        std::mem::take(&mut self.events)
    }

    pub(super) fn screen_fade_alpha(&self) -> f32 {
        self.current
            .as_ref()
            .map(TransitionGroupState::screen_fade_alpha)
            .or_else(|| {
                self.draw_current
                    .as_ref()
                    .map(TransitionGroupState::screen_fade_alpha)
            })
            .or_else(|| {
                self.draw_secondary
                    .as_ref()
                    .map(TransitionGroupState::screen_fade_alpha)
            })
            .unwrap_or(0.0)
    }
}

impl GameClientUi {
    /// Returns the active full-screen fade alpha in the inclusive range 0..=1.
    #[must_use]
    pub fn screen_fade_alpha(&self) -> f32 {
        self.transitions.screen_fade_alpha()
    }

    /// Drains sound events emitted by the completed logical transition frames.
    pub fn take_transition_events(&mut self) -> Vec<UiTransitionEvent> {
        self.transitions.take_events()
    }
}
