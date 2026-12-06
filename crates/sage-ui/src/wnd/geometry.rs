//! Screen-rect parsing and display scaling for `.wnd` files (split out of `wnd.rs`).
use super::{ScreenRect, WndError};

pub(super) fn parse_screen_rect(
    value: &str,
    display_width: i32,
    display_height: i32,
) -> Result<ScreenRect, WndError> {
    let mut numbers: Vec<i32> = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for piece in value
        .split([',', ':', ' ', '\t', '\n', '\r', '='])
        .filter(|piece| !piece.is_empty())
    {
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
    if creation_width <= 0 || creation_height <= 0 {
        return Err(WndError::InvalidScreenRect(value.trim().to_owned()));
    }
    let left = scale(numbers[0], display_width, creation_width);
    let top = scale(numbers[1], display_height, creation_height);
    let right = scale(numbers[2], display_width, creation_width);
    let bottom = scale(numbers[3], display_height, creation_height);
    Ok(ScreenRect {
        x: left,
        y: top,
        width: right.saturating_sub(left),
        height: bottom.saturating_sub(top),
        creation_width,
        creation_height,
    })
}

/// Scales a coordinate by `display / creation` with C's truncating division.
pub(super) fn scale(value: i32, display: i32, creation: i32) -> i32 {
    if creation <= 0 || display <= 0 {
        return value;
    }
    let scaled = i64::from(value) * i64::from(display) / i64::from(creation);
    i32::try_from(scaled).unwrap_or(if scaled < 0 { i32::MIN } else { i32::MAX })
}
