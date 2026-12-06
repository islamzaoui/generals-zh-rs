//! `MappedImage` blocks from `MappedImages/*.ini`.
//!
//! Ported from: `Core/GameEngine/Source/Common/INI/INIMappedImage.cpp`
//! (`INI::parseMappedImageDefinition`) and `Core/GameEngine/Source/GameClient/System/Image.cpp`
//! (`Image::m_imageFieldParse`: `Texture`, `TextureWidth`, `TextureHeight`, `Coords`, `Status`).

use sage_ini::block::{FieldSpec, IniBlockDef};
use sage_ini::value::{FieldError, parse_int, parse_names, parse_text};

/// One atlas sub-image plus its UI status set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MappedImageDefinition {
    /// Texture that holds the image.
    pub texture: String,
    /// Width of the source texture in pixels.
    pub texture_width: i32,
    /// Height of the source texture in pixels.
    pub texture_height: i32,
    /// Source rectangle in texture pixels, as `[left, top, right, bottom]`.
    pub coords: [i32; 4],
    /// Status flags that gate where the image may be drawn.
    pub status: Vec<String>,
}

impl IniBlockDef for MappedImageDefinition {
    const BLOCK: &'static str = "MappedImage";

    const FIELDS: &'static [FieldSpec<Self>] = &[
        FieldSpec {
            name: "Texture",
            set: |target, values| {
                target.texture = parse_text(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "TextureWidth",
            set: |target, values| {
                target.texture_width = parse_int(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "TextureHeight",
            set: |target, values| {
                target.texture_height = parse_int(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "Coords",
            set: set_coords,
        },
        FieldSpec {
            name: "Status",
            set: |target, values| {
                target.status = parse_names(values)?;
                Ok(())
            },
        },
    ];
}

/// Parses `Coords = Left:n Top:n Right:n Bottom:n` (or four positional integers).
fn set_coords(target: &mut MappedImageDefinition, values: &[String]) -> Result<(), FieldError> {
    let numbers: Vec<&str> = values
        .iter()
        .map(|value| value.split_once(':').map_or(value.as_str(), |(_, n)| n))
        .collect();
    if numbers.len() != 4 {
        return Err(FieldError::Coordinate {
            value: values.join(" "),
            expected: 4,
        });
    }
    let mut coords = [0_i32; 4];
    for (slot, number) in coords.iter_mut().zip(numbers) {
        *slot = number
            .parse::<i32>()
            .map_err(|_| FieldError::Integer(number.to_owned()))?;
    }
    target.coords = coords;
    Ok(())
}
