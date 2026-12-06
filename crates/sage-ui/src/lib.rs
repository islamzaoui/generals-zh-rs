//! SAGE UI engine primitives: WND layout parsing, retained windows, styles, and localization.
//!
//! The WND reader builds a retained tree of window definitions with display-scaled,
//! parent-relative rectangles. The CSF and STR readers provide the `GameTextManager` label lookup
//! used by layout consumers.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GUI/GameWindowManagerScript.cpp`,
//! `Core/GameEngine/Source/GameClient/GUI/WindowLayout.cpp`, and
//! `Core/GameEngine/Source/GameClient/GameText.cpp`.

#![warn(missing_docs)]

pub mod csf;
pub mod cursor;
pub mod font;
pub mod gadget;
pub mod gametext;
pub mod image;
pub mod ini;
pub mod strfile;
pub mod window_manager;
pub mod window_style;
pub mod wnd;

pub use csf::{CsfEntry, CsfError, CsfTable, parse_csf};
pub use cursor::{CursorAnimation, CursorCollection, CursorDefinition, CursorError, CursorFrame};
pub use font::{
    DisplayString, FontConfiguration, FontError, FontKey, FontLibrary, FontMetrics, GlyphAtlas,
    GlyphAtlasBuilder, GlyphBitmap, GlyphMetric, GlyphRasterizer, PositionedGlyph, RasterizedFont,
    ResolutionFontSizeMethod, TextLayout, TextLayoutOptions, TextLine,
};
pub use gadget::{
    ComboBoxConfig, ComboBoxItem, EntryFieldConfig, EntryFilter, Gadget, GadgetError, GadgetInput,
    GadgetKey, GadgetKeyState, GadgetMessage, GadgetType, ListBoxCell, ListBoxConfig,
    MAX_TAB_PANES, TabControlConfig, TabEdge, TabOrientation,
};
pub use gametext::{FormatArg, GameText, LoadedTable, StringTableKind, format_text};
pub use image::{
    ImageDrawCommand, ImageRect, MappedImage, MappedImageCollection, MappedImageError,
    MappedImageStatus,
};
pub use strfile::{StrFileError, StringEntry, parse_string_table};
pub use window_manager::{
    GWM_USER, GameWindow, GwmMessage, LayoutCallbackPhase, MouseButton, MouseEvent,
    UnknownGwmMessage, WindowBounds, WindowCallbackDispatcher, WindowCallbackResult, WindowId,
    WindowInputEvent, WindowLayoutId, WindowManager, WindowManagerError, WindowMsgData,
    WindowMsgHandledType, WindowPoint, WindowSystemMessage,
};
pub use window_style::{
    ColorRgba, DrawData, FontSpec, TextColors, WindowCallbacks, WindowColor, WindowStatus,
    WindowStyle, WindowType,
};
pub use wnd::{LayoutDefaults, LayoutScript, ScreenRect, WindowDefinition, WndError, parse_layout};

/// UI and localization errors.
#[derive(Debug, thiserror::Error)]
pub enum UiError {
    /// Invalid `.csf` string table.
    #[error("invalid CSF string table: {0}")]
    Csf(#[from] CsfError),
    /// Invalid `.str` string table.
    #[error("invalid string file: {0}")]
    StringFile(#[from] StrFileError),
    /// No string table exists in the mounted assets.
    #[error("no Generals string table is mounted")]
    MissingStringTable,
    /// Invalid WND layout script.
    #[error("invalid window layout: {0}")]
    WindowLayout(#[from] WndError),
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod wnd_tests;
