//! Window types, status/style bitsets, colors, fonts, and draw data.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GUI/GameWindowManagerScript.cpp`
//! (`WindowStatusNames`, `WindowStyleNames`), `Core/GameEngine/Include/GameClient/GameWindow.h`
//! (`WIN_STATUS_*`, `GWS_*`), `Core/GameEngine/Include/GameClient/WinInstanceData.h`
//! (`WinDrawData`, `TextDrawData`), and `Core/GameEngine/Include/GameClient/GameFont.h`.

use bitflags::bitflags;

bitflags! {
    /// Window status flags in the order of the upstream `WindowStatusNames` table.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct WindowStatus: u32 {
        /// Receives input.
        const ACTIVE = 1 << 0;
        /// Toggles when clicked.
        const TOGGLE = 1 << 1;
        /// Can be dragged.
        const DRAGABLE = 1 << 2;
        /// Accepts input and draws enabled.
        const ENABLED = 1 << 3;
        /// Hidden from drawing and input.
        const HIDDEN = 1 << 4;
        /// Stays above its siblings.
        const ABOVE = 1 << 5;
        /// Stays below its siblings.
        const BELOW = 1 << 6;
        /// Draws an image.
        const IMAGE = 1 << 7;
        /// Participates in tab order.
        const TABSTOP = 1 << 8;
        /// Never receives input.
        const NOINPUT = 1 << 9;
        /// Never receives focus.
        const NOFOCUS = 1 << 10;
        /// Marked for destruction.
        const DESTROYED = 1 << 11;
        /// Draws a border.
        const BORDER = 1 << 12;
        /// Uses smooth text rendering.
        const SMOOTH_TEXT = 1 << 13;
        /// Single-line text.
        const ONE_LINE = 1 << 14;
        /// Does not flush the draw buffer after drawing.
        const NO_FLUSH = 1 << 15;
        /// Draws see-through.
        const SEE_THRU = 1 << 16;
        /// Handles right clicks.
        const RIGHT_CLICK = 1 << 17;
        /// Centers wrapped text.
        const WRAP_CENTERED = 1 << 18;
        /// Draws like a check box.
        const CHECK_LIKE = 1 << 19;
        /// Draws a hotkey underline.
        const HOTKEY_TEXT = 1 << 20;
        /// Uses the overlay draw states.
        const USE_OVERLAY_STATES = 1 << 21;
        /// Acknowledged but not ready for input.
        const NOT_READY = 1 << 22;
        /// Flashes.
        const FLASHING = 1 << 23;
        /// Always draws its text color.
        const ALWAYS_COLOR = 1 << 24;
        /// Activates on mouse down instead of mouse up.
        const ON_MOUSE_DOWN = 1 << 25;
    }
}

bitflags! {
    /// Window style flags in the order of the upstream `WindowStyleNames` table.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct WindowStyle: u32 {
        /// Push button gadget.
        const PUSH_BUTTON = 1 << 0;
        /// Radio button gadget.
        const RADIO_BUTTON = 1 << 1;
        /// Check box gadget.
        const CHECK_BOX = 1 << 2;
        /// Vertical slider gadget.
        const VERT_SLIDER = 1 << 3;
        /// Horizontal slider gadget.
        const HORZ_SLIDER = 1 << 4;
        /// Scroll list box gadget.
        const SCROLL_LIST_BOX = 1 << 5;
        /// Entry field gadget.
        const ENTRY_FIELD = 1 << 6;
        /// Static text gadget.
        const STATIC_TEXT = 1 << 7;
        /// Progress bar gadget.
        const PROGRESS_BAR = 1 << 8;
        /// Plain user window.
        const USER = 1 << 9;
        /// Tracks the mouse.
        const MOUSE_TRACK = 1 << 10;
        /// Animated window.
        const ANIMATED = 1 << 11;
        /// Participates in tab order.
        const TABSTOP = 1 << 12;
        /// Tab control gadget.
        const TAB_CONTROL = 1 << 13;
        /// Tab pane child of a tab control.
        const TAB_PANE = 1 << 14;
        /// Combo box gadget.
        const COMBO_BOX = 1 << 15;
    }
}

/// A `WINDOWTYPE` value, matching the gadget factory names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WindowType {
    /// Plain window (`USER`).
    User,
    /// Tab pane (`TABPANE`).
    TabPane,
    /// Push button.
    PushButton,
    /// Radio button.
    RadioButton,
    /// Check box.
    CheckBox,
    /// Vertical slider.
    VerticalSlider,
    /// Horizontal slider.
    HorizontalSlider,
    /// Scroll list box.
    ScrollListBox,
    /// Text entry field.
    EntryField,
    /// Static text.
    StaticText,
    /// Progress bar.
    ProgressBar,
    /// Tab control.
    TabControl,
    /// Combo box.
    ComboBox,
}

impl WindowType {
    /// Resolves a `WINDOWTYPE` token, case-insensitively like `createGadget`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let upper = name.trim().to_ascii_uppercase();
        Some(match upper.as_str() {
            "USER" => Self::User,
            "TABPANE" => Self::TabPane,
            "PUSHBUTTON" => Self::PushButton,
            "RADIOBUTTON" => Self::RadioButton,
            "CHECKBOX" => Self::CheckBox,
            "VERTSLIDER" => Self::VerticalSlider,
            "HORZSLIDER" => Self::HorizontalSlider,
            "SCROLLLISTBOX" => Self::ScrollListBox,
            "ENTRYFIELD" => Self::EntryField,
            "STATICTEXT" => Self::StaticText,
            "PROGRESSBAR" => Self::ProgressBar,
            "TABCONTROL" => Self::TabControl,
            "COMBOBOX" => Self::ComboBox,
            _ => return None,
        })
    }

    /// The tag this type was parsed from.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::User => "USER",
            Self::TabPane => "TABPANE",
            Self::PushButton => "PUSHBUTTON",
            Self::RadioButton => "RADIOBUTTON",
            Self::CheckBox => "CHECKBOX",
            Self::VerticalSlider => "VERTSLIDER",
            Self::HorizontalSlider => "HORZSLIDER",
            Self::ScrollListBox => "SCROLLLISTBOX",
            Self::EntryField => "ENTRYFIELD",
            Self::StaticText => "STATICTEXT",
            Self::ProgressBar => "PROGRESSBAR",
            Self::TabControl => "TABCONTROL",
            Self::ComboBox => "COMBOBOX",
        }
    }

    /// Style bit `createWindow`/`createGadget` forces for this type.
    #[must_use]
    pub fn base_style(self) -> WindowStyle {
        match self {
            Self::User => WindowStyle::USER,
            Self::TabPane => WindowStyle::TAB_PANE,
            Self::PushButton => WindowStyle::PUSH_BUTTON,
            Self::RadioButton => WindowStyle::RADIO_BUTTON,
            Self::CheckBox => WindowStyle::CHECK_BOX,
            Self::VerticalSlider => WindowStyle::VERT_SLIDER,
            Self::HorizontalSlider => WindowStyle::HORZ_SLIDER,
            Self::ScrollListBox => WindowStyle::SCROLL_LIST_BOX,
            Self::EntryField => WindowStyle::ENTRY_FIELD,
            Self::StaticText => WindowStyle::STATIC_TEXT,
            Self::ProgressBar => WindowStyle::PROGRESS_BAR,
            Self::TabControl => WindowStyle::TAB_CONTROL,
            Self::ComboBox => WindowStyle::COMBO_BOX,
        }
    }
}

/// A window color; `Undefined` is `WIN_COLOR_UNDEFINED` (transparent).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowColor {
    /// Transparent / not specified.
    #[default]
    Undefined,
    /// An opaque RGB color.
    Rgb(u8, u8, u8),
}

/// An RGBA color used by text and draw data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ColorRgba {
    /// Red channel.
    pub r: u8,
    /// Green channel.
    pub g: u8,
    /// Blue channel.
    pub b: u8,
    /// Alpha channel.
    pub a: u8,
}

impl ColorRgba {
    /// Builds a color from four channels.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// Enabled/disabled/hilite text colors with their border colors (`parseTextColor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextColors {
    /// Enabled text color.
    pub enabled: ColorRgba,
    /// Enabled border color.
    pub enabled_border: ColorRgba,
    /// Disabled text color.
    pub disabled: ColorRgba,
    /// Disabled border color.
    pub disabled_border: ColorRgba,
    /// Hilited text color.
    pub hilite: ColorRgba,
    /// Hilited border color.
    pub hilite_border: ColorRgba,
}

/// One `WinDrawData` entry: an image name plus fill and border colors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawData {
    /// `MappedImage` name, or `NoImage`.
    pub image: String,
    /// Fill color.
    pub color: ColorRgba,
    /// Border color.
    pub border_color: ColorRgba,
}

impl Default for DrawData {
    fn default() -> Self {
        Self {
            image: "NoImage".to_owned(),
            color: ColorRgba::default(),
            border_color: ColorRgba::default(),
        }
    }
}

/// A `FONT = NAME: "...", SIZE: n, BOLD: n;` attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontSpec {
    /// Font face name.
    pub name: String,
    /// Point size.
    pub size: i32,
    /// Whether the face is bold.
    pub bold: bool,
}

/// Callback names a `.wnd` file assigns; the shell resolves them in Phase 3.5.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowCallbacks {
    /// `SYSTEMCALLBACK`.
    pub system: String,
    /// `INPUTCALLBACK`.
    pub input: String,
    /// `TOOLTIPCALLBACK`.
    pub tooltip: String,
    /// `DRAWCALLBACK`.
    pub draw: String,
}
