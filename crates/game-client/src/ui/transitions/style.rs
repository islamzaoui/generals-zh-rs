//! Transition style tokens and visual parameters.
//!
//! Ported from: Core/GameEngine/Include/GameClient/GameWindowTransitions.h
//! Ported from: Core/GameEngine/Source/GameClient/GUI/GameWindowTransitionsStyles.cpp

use sage_ui::{MappedImage, WindowBounds};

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
            Self::ButtonFlash => 17,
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

    /// Evaluates this style at one logical frame of its transition sequence.
    ///
    /// This is the forward (`m_isForward == TRUE`) evaluation. Reverse playback
    /// differs only for BUTTONFLASH; use [`Self::visual_for`] when the group
    /// direction is known.
    #[allow(clippy::cast_precision_loss)]
    pub fn visual(self, frame: u32) -> UiTransitionVisual {
        let progress = frame as f32 / self.frame_length().max(1) as f32;
        let progress = progress.clamp(0.0, 1.0);
        match self {
            // FadeTransition::draw draws the enabled image with alpha 25 * frame
            // (FADETRANSITION_FADE_IN_1..FADETRANSITION_FADE_IN_9) and shows the
            // untouched window on FADETRANSITION_END.
            Self::WindowFade => UiTransitionVisual {
                opacity: match frame {
                    0 => 0.0,
                    // FADETRANSITION_END
                    10.. => 1.0,
                    _ => (frame * 25) as f32 / 255.0,
                },
                ..UiTransitionVisual::default()
            },
            Self::WindowScaleUp | Self::ScoreScaleUp => UiTransitionVisual {
                scale: progress,
                hide_window_content: frame == 0,
                ..UiTransitionVisual::default()
            },
            Self::MainMenuScaleUp => UiTransitionVisual::default(),
            Self::MainMenuMediumScaleUp | Self::MainMenuSmallScaleDown => {
                UiTransitionVisual::default()
            }
            Self::TextType => UiTransitionVisual {
                text_reveal_characters: Some(frame as usize),
                hide_window_content: true,
                ..UiTransitionVisual::default()
            },
            Self::CountUp => UiTransitionVisual {
                hide_window_content: frame == 0,
                ..UiTransitionVisual::default()
            },
            Self::Flash => {
                let (fill, border) = match frame {
                    1 => (33.0, 100.0),
                    2 => (66.0, 150.0),
                    3 => (99.0, 200.0),
                    4 => (75.0, 250.0),
                    5 => (50.0, 250.0),
                    6 => (25.0, 250.0),
                    7 => (10.0, 250.0),
                    _ => (0.0, 0.0),
                };
                UiTransitionVisual {
                    flash_fill_alpha: fill / 255.0,
                    flash_border_alpha: border / 255.0,
                    ..UiTransitionVisual::default()
                }
            }
            Self::ButtonFlash => {
                let (fill, border, gradient) = button_flash_alphas(frame);
                UiTransitionVisual {
                    flash_fill_alpha: fill / 255.0,
                    flash_border_alpha: border / 255.0,
                    flash_gradient_alpha: gradient / 255.0,
                    ..UiTransitionVisual::default()
                }
            }
            Self::FullFade => {
                let midpoint = (self.frame_length() / 2).max(1);
                let alpha = if frame <= midpoint {
                    frame as f32 / midpoint as f32
                } else {
                    (self.frame_length().saturating_sub(frame)) as f32 / midpoint as f32
                };
                UiTransitionVisual {
                    full_fade_alpha: alpha.clamp(0.0, 1.0),
                    ..UiTransitionVisual::default()
                }
            }
            Self::ScreenFade => {
                let denominator = self.frame_length().saturating_sub(1).max(1) as f32;
                UiTransitionVisual {
                    screen_fade_alpha: (frame as f32 / denominator).clamp(0.0, 1.0),
                    ..UiTransitionVisual::default()
                }
            }
            Self::TextOnFrame | Self::ControlBarArrow | Self::ReverseSound => {
                UiTransitionVisual::default()
            }
        }
    }

    /// Evaluates one logical frame in the group's current playback direction.
    ///
    /// `ButtonFlashTransition::update` remaps `m_drawState` when `m_isForward` is
    /// false, so reverse playback is not the forward envelope played backwards.
    #[must_use]
    pub fn visual_for(self, frame: u32, reversed: bool) -> UiTransitionVisual {
        if reversed && self == Self::ButtonFlash {
            let (fill, border, gradient) = button_flash_reverse_alphas(frame);
            return UiTransitionVisual {
                flash_fill_alpha: fill / 255.0,
                flash_border_alpha: border / 255.0,
                flash_gradient_alpha: gradient / 255.0,
                ..UiTransitionVisual::default()
            };
        }
        self.visual(frame)
    }
}

/// Forward BUTTONFLASH draw-state alphas copied from `ButtonFlashTransition::draw`.
fn button_flash_alphas(frame: u32) -> (f32, f32, f32) {
    match frame {
        1 => (75.0, 100.0, 0.0),
        2 => (150.0, 150.0, 0.0),
        3 => (200.0, 200.0, 0.0),
        // BUTTONFLASHTRANSITION_FADE_TO_BACKGROUND_1..4
        4 => (150.0, 250.0, 0.0),
        5 => (100.0, 250.0, 0.0),
        6 => (50.0, 250.0, 0.0),
        7 => (15.0, 250.0, 0.0),
        // BUTTONFLASHTRANSITION_FADE_TO_GRADE_IN_1..FADE_TO_GRADE_OUT_4
        11 => (0.0, 0.0, 100.0),
        12 => (0.0, 0.0, 200.0),
        13 => (0.0, 0.0, 150.0),
        14 => (0.0, 0.0, 100.0),
        15 => (0.0, 0.0, 50.0),
        16 => (0.0, 0.0, 17.0),
        _ => (0.0, 0.0, 0.0),
    }
}

/// Reverse BUTTONFLASH draw states from `ButtonFlashTransition::update`.
fn button_flash_reverse_alphas(frame: u32) -> (f32, f32, f32) {
    match frame {
        // FADE_IN_1 -> FADE_TO_BACKGROUND_4
        1 => (15.0, 250.0, 0.0),
        // FADE_IN_2 -> FADE_TO_BACKGROUND_3
        2 => (50.0, 250.0, 0.0),
        // FADE_IN_3 -> FADE_TO_BACKGROUND_2
        3 => (100.0, 250.0, 0.0),
        // FADE_TO_BACKGROUND_1 stays FADE_TO_BACKGROUND_1
        4 => (150.0, 250.0, 0.0),
        // FADE_TO_BACKGROUND_2 -> FADE_IN_3
        5 => (200.0, 200.0, 0.0),
        // FADE_TO_BACKGROUND_3 -> FADE_IN_2
        6 => (150.0, 150.0, 0.0),
        // FADE_TO_BACKGROUND_4 -> FADE_IN_1
        7 => (75.0, 100.0, 0.0),
        // FADE_TO_GRADE_IN_1 -> FADE_TO_GRADE_OUT_4
        11 => (0.0, 0.0, 17.0),
        // FADE_TO_GRADE_IN_2 -> FADE_TO_GRADE_OUT_3
        12 => (0.0, 0.0, 50.0),
        // FADE_TO_GRADE_OUT_1 -> FADE_TO_GRADE_OUT_2
        13 => (0.0, 0.0, 100.0),
        // FADE_TO_GRADE_OUT_2 -> FADE_TO_GRADE_OUT_1
        14 => (0.0, 0.0, 150.0),
        // FADE_TO_GRADE_OUT_3 -> FADE_TO_GRADE_IN_2
        15 => (0.0, 0.0, 200.0),
        // FADE_TO_GRADE_OUT_4 -> FADE_TO_GRADE_IN_1
        16 => (0.0, 0.0, 100.0),
        _ => (0.0, 0.0, 0.0),
    }
}

/// A side effect produced by an upstream WND transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiTransitionEvent {
    /// Play a named audio event from the mounted sound-effect table.
    PlaySound(&'static str),
}

/// Main Menu grow-marker image interpolation during a scale-up transition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MainMenuGrowVisual {
    /// Original button rectangle in absolute screen coordinates.
    pub source_bounds: WindowBounds,
    /// Destination grow-marker rectangle in absolute screen coordinates.
    pub target_bounds: WindowBounds,
    /// Linear interpolation progress in the inclusive range 0..=1.
    pub progress: f32,
    /// Whether the image expands or contracts around the source window's center.
    pub centered: bool,
    /// Whether the animated image comes from the source window's disabled draw state.
    pub disabled_art: bool,
}

/// A mapped ControlBarArrow image selected from the active ControlBarScheme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlBarArrowImage {
    /// Mapped-image name resolved by the WND sprite renderer.
    pub name: String,
    /// Visible mapped-image width in pixels.
    pub width: u32,
    /// Visible mapped-image height in pixels.
    pub height: u32,
}

impl ControlBarArrowImage {
    /// Creates a ControlBarArrow configuration when the mapped image has non-zero dimensions.
    #[must_use]
    pub fn new(name: impl Into<String>, width: u32, height: u32) -> Option<Self> {
        let name = name.into();
        (!name.is_empty() && width > 0 && height > 0).then_some(Self {
            name,
            width,
            height,
        })
    }

    /// Builds the configuration directly from a resolved mapped image's logical dimensions.
    #[must_use]
    pub fn from_mapped_image(image: &MappedImage) -> Option<Self> {
        Self::new(image.name.clone(), image.image_size[0], image.image_size[1])
    }
}

/// One frame of the ControlBarArrow overlay.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlBarArrowVisual {
    /// Screen-space rectangle for the selected scheme's arrow artwork.
    pub bounds: WindowBounds,
    /// Fade opacity in the inclusive range 0..=1.
    pub alpha: f32,
}

/// Visual transform applied to one retained window while a transition is active.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiTransitionVisual {
    /// Window content opacity multiplier in the inclusive range 0..=1.
    pub opacity: f32,
    /// Uniform scale around the window center.
    pub scale: f32,
    /// White flash fill alpha in the inclusive range 0..=1.
    pub flash_fill_alpha: f32,
    /// White flash outline alpha in the inclusive range 0..=1.
    pub flash_border_alpha: f32,
    /// ButtonFlash gradient-image alpha in the inclusive range 0..=1.
    pub flash_gradient_alpha: f32,
    /// Character count to reveal for a TEXTTYPE transition.
    pub text_reveal_characters: Option<usize>,
    /// Whether normal WND fill, artwork, and gadget geometry are hidden.
    pub hide_window_content: bool,
    /// Numeric value to render during a COUNTUP transition.
    pub count_up_value: Option<u32>,
    /// Black fill and Zero Hour blue outline alpha for FULLFADE.
    pub full_fade_alpha: f32,
    /// Full-viewport black overlay alpha for SCREENFADE.
    pub screen_fade_alpha: f32,
    /// Source button artwork moving to the authored Main Menu marker or sibling window.
    pub main_menu_grow: Option<MainMenuGrowVisual>,
    /// Moving ControlBarScheme GenArrow overlay, when the specialized transition is active.
    pub control_bar_arrow: Option<ControlBarArrowVisual>,
}

impl Default for UiTransitionVisual {
    fn default() -> Self {
        Self {
            opacity: 1.0,
            scale: 1.0,
            flash_fill_alpha: 0.0,
            flash_border_alpha: 0.0,
            flash_gradient_alpha: 0.0,
            text_reveal_characters: None,
            hide_window_content: false,
            count_up_value: None,
            full_fade_alpha: 0.0,
            screen_fade_alpha: 0.0,
            main_menu_grow: None,
            control_bar_arrow: None,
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
