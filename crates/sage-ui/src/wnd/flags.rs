//! Bit-string and status/style name tables for `.wnd` files (split out of `wnd.rs`).
use super::{WindowStatus, WindowStyle};

/// Splits a bit string (`A+B+C`) over the given name table.
pub(super) fn parse_bits(value: &str, names: &[&str]) -> u32 {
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

pub(super) const STATUS_NAMES: [&str; 26] = [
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

pub(super) const STYLE_NAMES: [&str; 16] = [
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

pub(super) fn parse_status(value: &str) -> WindowStatus {
    WindowStatus::from_bits_truncate(parse_bits(value, &STATUS_NAMES))
}

pub(super) fn parse_style(value: &str) -> WindowStyle {
    WindowStyle::from_bits_truncate(parse_bits(value, &STYLE_NAMES))
}


