//! Transition style tokens and visual parameters.

use sage_ui::WindowBounds;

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
    pub(super) fn visual(self, frame: u32) -> UiTransitionVisual {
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

