//! `.wnd` layout script reader.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GUI/GameWindowManagerScript.cpp`
//! (`winCreateFromScript`, `parseWindow`, `parseChildWindows`, `parseLayoutBlock`,
//! `readUntilSemicolon`, `parseScreenRect`, `parseStatus`, `parseStyle`, `parseName`, `parseText`,
//! `parseTooltipText`, `parseFont`, `parseTextColor`, `parseDrawData`, `parseDefaultColor`,
//! `getDataTemplate`) and `Core/GameEngine/Source/GameClient/GUI/WindowLayout.cpp`
//! (`WindowLayout::load`).
//!
//! A layout file starts with `FILE_VERSION = n`, optionally carries a `STARTLAYOUTBLOCK` with the
//! `LAYOUTINIT`/`LAYOUTUPDATE`/`LAYOUTSHUTDOWN` callback names, then declares default colors and
//! fonts followed by nested `WINDOW` blocks. Every window starts with a `WINDOWTYPE` and a
//! `SCREENRECT` (upper-left, bottom-right, and the creation resolution the coordinates were authored
//! at) and continues with `KEY = value;` attributes; `CHILD` introduces nested windows that end with
//! `ENDALLCHILDREN`. The parser scales each rect by the display size over the creation resolution,
//! exactly as `parseScreenRect` does, so the reader needs the current display size.

use crate::window_style::{
    ColorRgba, DrawData, FontSpec, TextColors, WindowCallbacks, WindowColor, WindowStatus,
    WindowStyle, WindowType,
};

/// Draw-data slots per window state (`MAX_DRAW_DATA`).
pub const MAX_DRAW_DATA: usize = 9;

/// An absolute, display-scaled window rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScreenRect {
    /// Left edge on screen.
    pub x: i32,
    /// Top edge on screen.
    pub y: i32,
    /// Width in pixels.
    pub width: i32,
    /// Height in pixels.
    pub height: i32,
    /// Width the file was authored at.
    pub creation_width: i32,
    /// Height the file was authored at.
    pub creation_height: i32,
}

/// One parsed `WINDOW` block and its children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowDefinition {
    /// `WINDOWTYPE` token.
    pub type_name: String,
    /// Resolved gadget type, when the token is a known one.
    pub window_type: Option<WindowType>,
    /// `NAME` attribute, e.g. `MainMenu.wnd:ButtonSinglePlayer`.
    pub name: String,
    /// `STATUS` bitset.
    pub status: WindowStatus,
    /// `STYLE` bitset, including the type's base style.
    pub style: WindowStyle,
    /// Scaled position and size.
    pub rect: ScreenRect,
    /// `TEXT` label, resolved through `GameText` by the window manager.
    pub text_label: String,
    /// `TOOLTIPTEXT` label.
    pub tooltip_label: String,
    /// `TOOLTIPDELAY` in frames.
    pub tooltip_delay: i32,
    /// `FONT` attribute, or the file default.
    pub font: Option<FontSpec>,
    /// `TEXTCOLOR` attribute.
    pub text_colors: Option<TextColors>,
    /// `ENABLEDDRAWDATA` entries.
    pub enabled_draw: Vec<DrawData>,
    /// `DISABLEDDRAWDATA` entries.
    pub disabled_draw: Vec<DrawData>,
    /// `HILITEDRAWDATA` entries.
    pub hilite_draw: Vec<DrawData>,
    /// Callback names.
    pub callbacks: WindowCallbacks,
    /// Nested windows.
    pub children: Vec<WindowDefinition>,
}

/// File-level defaults every window inherits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayoutDefaults {
    /// `ENABLEDCOLOR`.
    pub enabled_color: WindowColor,
    /// `DISABLEDCOLOR`.
    pub disabled_color: WindowColor,
    /// `HILITECOLOR`.
    pub hilite_color: WindowColor,
    /// `SELECTEDCOLOR`.
    pub selected_color: WindowColor,
    /// `TEXTCOLOR`.
    pub text_color: WindowColor,
    /// `BACKGROUNDCOLOR`.
    pub background_color: WindowColor,
    /// `FONT`.
    pub font: Option<FontSpec>,
}

/// A parsed layout file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayoutScript {
    /// `FILE_VERSION`.
    pub version: u32,
    /// `LAYOUTINIT` callback name, `[None]` when the file has no layout block.
    pub init: String,
    /// `LAYOUTUPDATE` callback name.
    pub update: String,
    /// `LAYOUTSHUTDOWN` callback name.
    pub shutdown: String,
    /// File defaults.
    pub defaults: LayoutDefaults,
    /// Root windows in file order.
    pub windows: Vec<WindowDefinition>,
}

/// Why a `.wnd` file could not be read.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WndError {
    /// The file does not start with a `FILE_VERSION` line.
    #[error("missing FILE_VERSION header")]
    MissingVersion,
    /// The version line does not hold a number.
    #[error("invalid FILE_VERSION value {0:?}")]
    InvalidVersion(String),
    /// A `WINDOW` block does not start with `WINDOWTYPE`.
    #[error("WINDOW block at byte {offset} does not start with WINDOWTYPE")]
    MissingWindowType {
        /// Byte offset of the block.
        offset: usize,
    },
    /// A `WINDOWTYPE` value is not followed by `SCREENRECT`.
    #[error("WINDOWTYPE {type_name:?} is not followed by SCREENRECT")]
    MissingScreenRect {
        /// Type token that was read.
        type_name: String,
    },
    /// `SCREENRECT` does not hold the three labeled coordinate pairs.
    #[error("invalid SCREENRECT {0:?}")]
    InvalidScreenRect(String),
    /// A window block ended without `END`.
    #[error("WINDOW {0:?} is not terminated by END")]
    UnterminatedWindow(String),
    /// Two windows in one file share a `NAME`.
    #[error("window name {0:?} is declared twice")]
    DuplicateName(String),
}

/// Reads one `.wnd` layout file for a display of `display_width` × `display_height`.
///
/// # Errors
///
/// Returns [`WndError`] when the header, a `WINDOW` block, or a `SCREENRECT` value is malformed.
pub fn parse_layout(
    source: &str,
    display_width: i32,
    display_height: i32,
) -> Result<LayoutScript, WndError> {
    let mut scanner = Scanner::new(source);
    let version = scanner.read_version()?;
    let mut script = LayoutScript {
        version,
        init: String::from("[None]"),
        update: String::from("[None]"),
        shutdown: String::from("[None]"),
        ..LayoutScript::default()
    };
    if version >= 2 {
        scanner.read_layout_block(&mut script)?;
    }
    let mut names: Vec<String> = Vec::new();
    while let Some(token) = scanner.token() {
        match token.to_ascii_uppercase().as_str() {
            "END" => {}
            "ENABLEDCOLOR" => script.defaults.enabled_color = scanner.color()?,
            "DISABLEDCOLOR" => script.defaults.disabled_color = scanner.color()?,
            "HILITECOLOR" => script.defaults.hilite_color = scanner.color()?,
            "SELECTEDCOLOR" => script.defaults.selected_color = scanner.color()?,
            "TEXTCOLOR" => script.defaults.text_color = scanner.color()?,
            "BACKGROUNDCOLOR" => script.defaults.background_color = scanner.color()?,
            "FONT" => script.defaults.font = parse_font(scanner.value()),
            "WINDOW" => {
                let window = parse_window(&mut scanner, &script.defaults, display_width, display_height)?;
                if !window.name.is_empty() && names.contains(&window.name) {
                    return Err(WndError::DuplicateName(window.name));
                }
                names.push(window.name.clone());
                script.windows.push(window);
            }
            _ => {
                scanner.value();
            }
        }
    }
    Ok(script)
}

fn parse_window(
    scanner: &mut Scanner<'_>,
    defaults: &LayoutDefaults,
    display_width: i32,
    display_height: i32,
) -> Result<WindowDefinition, WndError> {
    let block_offset = scanner.offset();
    let Some(type_token) = scanner.token() else {
        return Err(WndError::MissingWindowType {
            offset: block_offset,
        });
    };
    if !type_token.eq_ignore_ascii_case("WINDOWTYPE") {
        return Err(WndError::MissingWindowType {
            offset: block_offset,
        });
    }
    let type_name = scanner.value().trim().to_owned();
    let Some(rect_token) = scanner.token() else {
        return Err(WndError::MissingScreenRect { type_name });
    };
    if !rect_token.eq_ignore_ascii_case("SCREENRECT") {
        return Err(WndError::MissingScreenRect { type_name });
    }
    let rect = parse_screen_rect(scanner.value(), display_width, display_height)?;
    let window_type = WindowType::from_name(&type_name);
    let mut window = WindowDefinition {
        type_name,
        window_type,
        name: String::new(),
        status: WindowStatus::default(),
        style: WindowStyle::default(),
        rect,
        text_label: String::new(),
        tooltip_label: String::new(),
        tooltip_delay: 0,
        font: defaults.font.clone(),
        text_colors: None,
        enabled_draw: Vec::new(),
        disabled_draw: Vec::new(),
        hilite_draw: Vec::new(),
        callbacks: WindowCallbacks::default(),
        children: Vec::new(),
    };
    if let Some(kind) = window_type {
        window.style |= kind.base_style();
    }

    while let Some(token) = scanner.token() {
        let upper = token.to_ascii_uppercase();
        match upper.as_str() {
            "END" => {
                return Ok(window);
            }
            "CHILD" => {
                parse_children(scanner, defaults, display_width, display_height, &mut window)?;
                return Ok(window);
            }
            "DATA" => {
                // `parseData` is obsolete upstream; the gadget data blocks below carry the values.
                scanner.value();
            }
            "NAME" => window.name = quoted(scanner.value()),
            "STATUS" => window.status = parse_status(scanner.value()),
            "STYLE" => window.style |= parse_style(scanner.value()),
            "TEXT" => window.text_label = quoted(scanner.value()),
            "TOOLTIPTEXT" => window.tooltip_label = quoted(scanner.value()),
            "TOOLTIPDELAY" => window.tooltip_delay = parse_int(scanner.value()),
            "FONT" => {
                if let Some(font) = parse_font(scanner.value()) {
                    window.font = Some(font);
                }
            }
            "TEXTCOLOR" => window.text_colors = parse_text_colors(scanner.value()),
            "ENABLEDDRAWDATA" => window.enabled_draw = parse_draw_data(scanner.value()),
            "DISABLEDDRAWDATA" => window.disabled_draw = parse_draw_data(scanner.value()),
            "HILITEDRAWDATA" => window.hilite_draw = parse_draw_data(scanner.value()),
            "SYSTEMCALLBACK" => window.callbacks.system = quoted(scanner.value()),
            "INPUTCALLBACK" => window.callbacks.input = quoted(scanner.value()),
            "TOOLTIPCALLBACK" => window.callbacks.tooltip = quoted(scanner.value()),
            "DRAWCALLBACK" => window.callbacks.draw = quoted(scanner.value()),
            _ => {
                // Unknown attributes are consumed and ignored, as `parseWindow` does.
                scanner.value();
            }
        }
    }
    Err(WndError::UnterminatedWindow(window.name))
}

fn parse_children(
    scanner: &mut Scanner<'_>,
    defaults: &LayoutDefaults,
    display_width: i32,
    display_height: i32,
    window: &mut WindowDefinition,
) -> Result<(), WndError> {
    while let Some(token) = scanner.token() {
        match token.to_ascii_uppercase().as_str() {
            "END" | "ENDALLCHILDREN" => return Ok(()),
            "WINDOW" => window.children.push(parse_window(
                scanner,
                defaults,
                display_width,
                display_height,
            )?),
            "TEXTCOLOR" | "ENABLEDCOLOR" | "DISABLEDCOLOR" | "HILITECOLOR" | "SELECTEDCOLOR"
            | "BACKGROUNDCOLOR" | "FONT" => {
                scanner.value();
            }
            _ => {
                scanner.value();
            }
        }
    }
    Ok(())
}

fn parse_screen_rect(value: &str, display_width: i32, display_height: i32) -> Result<ScreenRect, WndError> {
    let mut numbers: Vec<i32> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for piece in value.split([',', ':', ' ', '=']).filter(|piece| !piece.is_empty()) {
        if let Ok(number) = piece.parse::<i32>() {
            numbers.push(number);
        } else {
            labels.push(piece.to_ascii_uppercase());
        }
    }
    if numbers.len() < 6
        || !labels.iter().any(|label| label == "UPPERLEFT")
        || !labels.iter().any(|label| label == "BOTTOMRIGHT")
        || !labels.iter().any(|label| label == "CREATIONRESOLUTION")
    {
        return Err(WndError::InvalidScreenRect(value.trim().to_owned()));
    }
    let creation_width = numbers[4];
    let creation_height = numbers[5];
    let left = scale(numbers[0], display_width, creation_width);
    let top = scale(numbers[1], display_height, creation_height);
    let right = scale(numbers[2], display_width, creation_width);
    let bottom = scale(numbers[3], display_height, creation_height);
    Ok(ScreenRect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
        creation_width,
        creation_height,
    })
}

/// Scales a coordinate by `display / creation` with C's truncating division.
fn scale(value: i32, display: i32, creation: i32) -> i32 {
    if creation <= 0 || display <= 0 {
        return value;
    }
    let scaled = i64::from(value) * i64::from(display) / i64::from(creation);
    i32::try_from(scaled).unwrap_or(if scaled < 0 { i32::MIN } else { i32::MAX })
}

/// Splits a bit string (`A+B+C`) over the given name table.
fn parse_bits(value: &str, names: &[&str]) -> u32 {
    let trimmed = value.trim();
    if trimmed.eq_ignore_ascii_case("NULL") || trimmed.is_empty() {
        return 0;
    }
    let mut bits = 0_u32;
    for flag in trimmed.split('+') {
        let flag = flag.trim();
        if let Some(index) = names
            .iter()
            .position(|name| name.eq_ignore_ascii_case(flag))
        {
            bits |= 1 << index;
        }
    }
    bits
}

const STATUS_NAMES: [&str; 26] = [
    "ACTIVE",
    "TOGGLE",
    "DRAGABLE",
    "ENABLED",
    "HIDDEN",
    "ABOVE",
    "BELOW",
    "IMAGE",
    "TABSTOP",
    "NOINPUT",
    "NOFOCUS",
    "DESTROYED",
    "BORDER",
    "SMOOTH_TEXT",
    "ONE_LINE",
    "NO_FLUSH",
    "SEE_THRU",
    "RIGHT_CLICK",
    "WRAP_CENTERED",
    "CHECK_LIKE",
    "HOTKEY_TEXT",
    "USE_OVERLAY_STATES",
    "NOT_READY",
    "FLASHING",
    "ALWAYS_COLOR",
    "ON_MOUSE_DOWN",
];

const STYLE_NAMES: [&str; 16] = [
    "PUSHBUTTON",
    "RADIOBUTTON",
    "CHECKBOX",
    "VERTSLIDER",
    "HORZSLIDER",
    "SCROLLLISTBOX",
    "ENTRYFIELD",
    "STATICTEXT",
    "PROGRESSBAR",
    "USER",
    "MOUSETRACK",
    "ANIMATED",
    "TABSTOP",
    "TABCONTROL",
    "TABPANE",
    "COMBOBOX",
];

fn parse_status(value: &str) -> WindowStatus {
    WindowStatus::from_bits_truncate(parse_bits(value, &STATUS_NAMES))
}

fn parse_style(value: &str) -> WindowStyle {
    WindowStyle::from_bits_truncate(parse_bits(value, &STYLE_NAMES))
}

/// Reads the value inside the first pair of double quotes.
fn quoted(value: &str) -> String {
    let Some(start) = value.find('"') else {
        return value.trim().to_owned();
    };
    let rest = &value[start + 1..];
    let end = rest.find('"').unwrap_or(rest.len());
    rest[..end].to_owned()
}

fn parse_int(value: &str) -> i32 {
    value
        .split([' ', ',', ';', '='])
        .find_map(|piece| piece.parse::<i32>().ok())
        .unwrap_or(0)
}

fn parse_font(value: &str) -> Option<FontSpec> {
    let name = value.split(',').find(|part| part.contains("NAME"))?;
    let name = quoted(name);
    let size = value
        .split(',')
        .find(|part| part.trim_start().to_ascii_uppercase().starts_with("SIZE"))
        .map_or(0, parse_int);
    let bold = value
        .split(',')
        .find(|part| part.trim_start().to_ascii_uppercase().starts_with("BOLD"))
        .map_or(0, parse_int);
    if name.is_empty() {
        return None;
    }
    Some(FontSpec {
        name,
        size,
        bold: bold != 0,
    })
}

/// `parseDefaultColor`: `TRANSPARENT` or three channel numbers.
fn parse_color_value(value: &str) -> WindowColor {
    if value.trim().eq_ignore_ascii_case("TRANSPARENT") {
        return WindowColor::Undefined;
    }
    let channels = rgba_channels(value);
    let get = |index: usize| channels.get(index).copied().unwrap_or(0);
    WindowColor::Rgb(get(0), get(1), get(2))
}

fn rgba_channels(value: &str) -> Vec<u8> {
    value
        .split([' ', ',', ':', '='])
        .filter_map(|piece| piece.parse::<i32>().ok())
        .filter_map(|channel| u8::try_from(channel).ok())
        .collect()
}

/// `parseTextColor`: three states, each a color and a border color.
fn parse_text_colors(value: &str) -> Option<TextColors> {
    let numbers: Vec<u8> = value
        .split([' ', ',', ':', '='])
        .filter_map(|piece| piece.parse::<i32>().ok())
        .filter_map(|channel| u8::try_from(channel).ok())
        .collect();
    if numbers.len() < 24 {
        return None;
    }
    let color = |start: usize| ColorRgba::new(numbers[start], numbers[start + 1], numbers[start + 2], numbers[start + 3]);
    Some(TextColors {
        enabled: color(0),
        enabled_border: color(4),
        disabled: color(8),
        disabled_border: color(12),
        hilite: color(16),
        hilite_border: color(20),
    })
}

/// `parseDrawData`: up to [`MAX_DRAW_DATA`] `IMAGE`/`COLOR`/`BORDERCOLOR` triples.
fn parse_draw_data(value: &str) -> Vec<DrawData> {
    let pieces: Vec<&str> = value
        .split([' ', ',', ':', '='])
        .filter(|piece| !piece.is_empty())
        .collect();
    let mut entries = Vec::new();
    let mut index = 0;
    while index + 8 < pieces.len() && entries.len() < MAX_DRAW_DATA {
        if !pieces[index].eq_ignore_ascii_case("IMAGE") {
            break;
        }
        let image = pieces[index + 1].to_owned();
        index += 2;
        if !pieces[index].eq_ignore_ascii_case("COLOR") {
            break;
        }
        index += 1;
        let color = read_rgba(&pieces, &mut index);
        if !pieces.get(index).is_some_and(|piece| piece.eq_ignore_ascii_case("BORDERCOLOR")) {
            break;
        }
        index += 1;
        let border_color = read_rgba(&pieces, &mut index);
        entries.push(DrawData {
            image,
            color,
            border_color,
        });
    }
    entries
}

fn read_rgba(pieces: &[&str], index: &mut usize) -> ColorRgba {
    let mut channels = [0_u8; 4];
    for channel in &mut channels {
        if let Some(piece) = pieces.get(*index) {
            *channel = piece.parse::<u8>().unwrap_or(0);
            *index += 1;
        }
    }
    ColorRgba::new(channels[0], channels[1], channels[2], channels[3])
}

struct Scanner<'a> {
    text: &'a str,
    position: usize,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, position: 0 }
    }

    fn offset(&self) -> usize {
        self.position
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.text[self.position..].chars().next() {
            if ch.is_whitespace() {
                self.position += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    /// Reads the next bare token (`WINDOW`, `END`, an attribute name).
    fn token(&mut self) -> Option<&'a str> {
        self.skip_whitespace();
        if self.position >= self.text.len() {
            return None;
        }
        let start = self.position;
        let mut end = self.position;
        for (offset, ch) in self.text[start..].char_indices() {
            if ch.is_whitespace() || matches!(ch, '=' | ';' | '"') {
                end = start + offset;
                break;
            }
            end = start + offset + ch.len_utf8();
        }
        if end == start {
            // A stray separator; skip it and try again.
            let ch = self.text[start..].chars().next()?;
            self.position = start + ch.len_utf8();
            return self.token();
        }
        self.position = end;
        Some(&self.text[start..end])
    }

    /// Reads an attribute value up to the next `;`, collapsing whitespace as
    /// `readUntilSemicolon` does.
    fn value(&mut self) -> &'a str {
        self.skip_whitespace();
        let start = self.position;
        let mut end = self.text.len();
        if let Some(offset) = self.text[start..].find(';') {
            end = start + offset;
            self.position = end + 1;
        } else {
            self.position = self.text.len();
        }
        self.text[start..end].trim()
    }

    fn read_version(&mut self) -> Result<u32, WndError> {
        let Some(token) = self.token() else {
            return Err(WndError::MissingVersion);
        };
        if token.starts_with('\u{feff}') {
            // Strip a UTF-8 BOM that some editors add in front of the header.
        }
        let token = token.trim_start_matches('\u{feff}');
        if !token.eq_ignore_ascii_case("FILE_VERSION") {
            return Err(WndError::MissingVersion);
        }
        let value = self.value();
        let number = value
            .trim_start_matches('=')
            .trim()
            .parse::<u32>()
            .map_err(|_| WndError::InvalidVersion(value.to_owned()))?;
        Ok(number)
    }

    fn read_layout_block(&mut self, script: &mut LayoutScript) -> Result<(), WndError> {
        let Some(token) = self.token() else {
            return Ok(());
        };
        if !token.eq_ignore_ascii_case("STARTLAYOUTBLOCK") {
            return Ok(());
        }
        while let Some(token) = self.token() {
            match token.to_ascii_uppercase().as_str() {
                "ENDLAYOUTBLOCK" => break,
                "LAYOUTINIT" => script.init = self.callback_name(),
                "LAYOUTUPDATE" => script.update = self.callback_name(),
                "LAYOUTSHUTDOWN" => script.shutdown = self.callback_name(),
                _ => {
                    self.value();
                }
            }
        }
        Ok(())
    }

    fn callback_name(&mut self) -> String {
        let value = self.value().trim_start_matches('=').trim();
        value.trim_matches('"').to_owned()
    }

    fn color(&mut self) -> Result<WindowColor, WndError> {
        let value = self.value();
        Ok(parse_color_value(value.trim_start_matches('=')))
    }
}
