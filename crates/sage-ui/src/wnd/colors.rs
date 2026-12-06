//! Color and draw-data parsing for `.wnd` files (split out of `wnd.rs`).
use super::{ColorRgba, DrawData, MAX_DRAW_DATA, TextColors, WindowColor};

/// `parseDefaultColor`: `TRANSPARENT` or three channel numbers.
pub(super) fn parse_color_value(value: &str) -> WindowColor {
    if value.trim().eq_ignore_ascii_case("TRANSPARENT") {
        return WindowColor::Undefined;
    }
    let channels = rgba_channels(value);
    let get = |index: usize| channels.get(index).copied().unwrap_or(0);
    WindowColor::Rgb(get(0), get(1), get(2))
}

pub(super) fn rgba_channels(value: &str) -> Vec<u8> {
    value
        .split([' ', '\t', '\n', '\r', ',', ':', '='])
        .filter_map(|piece| piece.parse::<i32>().ok())
        .filter_map(|channel| u8::try_from(channel).ok())
        .collect()
}

/// `parseTextColor`: three states, each a color and a border color.
pub(super) fn parse_text_colors(value: &str) -> Option<TextColors> {
    let numbers: Vec<u8> = value
        .split([' ', '\t', '\n', '\r', ',', ':', '='])
        .filter_map(|piece| piece.parse::<i32>().ok())
        .filter_map(|channel| u8::try_from(channel).ok())
        .collect();
    if numbers.len() < 24 {
        return None;
    }
    let color = |start: usize| {
        ColorRgba::new(
            numbers[start],
            numbers[start + 1],
            numbers[start + 2],
            numbers[start + 3],
        )
    };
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
pub(super) fn parse_draw_data(value: &str) -> Vec<DrawData> {
    let pieces: Vec<&str> = value
        .split([' ', '\t', '\n', '\r', ',', ':', '='])
        .filter(|piece| !piece.is_empty())
        .collect();
    let mut entries = Vec::new();
    let mut index = 0;
    while index + 11 < pieces.len() && entries.len() < MAX_DRAW_DATA {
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
        if !pieces
            .get(index)
            .is_some_and(|piece| piece.eq_ignore_ascii_case("BORDERCOLOR"))
        {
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

pub(super) fn read_rgba(pieces: &[&str], index: &mut usize) -> ColorRgba {
    let mut channels = [0_u8; 4];
    for channel in &mut channels {
        if let Some(piece) = pieces.get(*index) {
            *channel = piece.parse::<u8>().unwrap_or(0);
            *index += 1;
        }
    }
    ColorRgba::new(channels[0], channels[1], channels[2], channels[3])
}
