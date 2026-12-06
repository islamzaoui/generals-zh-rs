//! `ShellMenuScheme` blocks: decorative images and lines drawn behind shell menus.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GUI/Shell/ShellMenuScheme.cpp`
//! (`ShellMenuSchemeManager::m_shellMenuSchemeFieldParseTable`, `parseImagePart`, `parseLinePart`,
//! `INI::parseShellMenuSchemeDefinition`).

use sage_ini::block::{IniBlockDef, ParseError};
use sage_ini::nested::{DefinitionError, NestedBlock, parse_nested, parse_nested_fields};

sage_ini::ini_block! {
    /// One `ImagePart` sub-block: a mapped image drawn at a position.
    pub struct ShellMenuSchemeImage : "ImagePart" {
        /// Top-left position in layout pixels (`Position`).
        "Position" => position: [i32; 2], icoord2 = [0, 0];
        /// Size in layout pixels (`Size`).
        "Size" => size: [i32; 2], icoord2 = [0, 0];
        /// Mapped-image name (`ImageName`).
        "ImageName" => image_name: String, text = String::new();
    }
}

sage_ini::ini_block! {
    /// One `LinePart` sub-block: a line drawn between two points.
    pub struct ShellMenuSchemeLine : "LinePart" {
        /// Line start in layout pixels (`StartPosition`).
        "StartPosition" => start_position: [i32; 2], icoord2 = [0, 0];
        /// Line end in layout pixels (`EndPosition`).
        "EndPosition" => end_position: [i32; 2], icoord2 = [0, 0];
        /// RGBA color (`Color`). Upstream's `GAME_COLOR_UNDEFINED` default is white with zero alpha.
        "Color" => color: [u8; 4], rgba = [255, 255, 255, 0];
        /// Line width in pixels (`Width`).
        "Width" => width: i32, integer = 1;
    }
}

/// One `ShellMenuScheme` block.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShellMenuScheme {
    /// Scheme name written on the block header.
    pub name: String,
    /// Image parts in source order.
    pub images: Vec<ShellMenuSchemeImage>,
    /// Line parts in source order.
    pub lines: Vec<ShellMenuSchemeLine>,
}

/// Parses every `ShellMenuScheme` block of one INI source, in source order.
///
/// # Errors
///
/// Returns [`DefinitionError`] for malformed nesting, an unknown sub-block, or a rejected field.
pub fn parse_shell_menu_schemes(
    source: &str,
    file: &str,
) -> Result<Vec<ShellMenuScheme>, DefinitionError> {
    parse_nested(source)?
        .iter()
        .filter(|block| block.kind == "ShellMenuScheme")
        .map(|block| scheme(block, file))
        .collect()
}

fn scheme(block: &NestedBlock, file: &str) -> Result<ShellMenuScheme, DefinitionError> {
    let mut result = ShellMenuScheme {
        name: block.name.clone().unwrap_or_default(),
        ..ShellMenuScheme::default()
    };
    for child in &block.children {
        if child.kind.eq_ignore_ascii_case(ShellMenuSchemeImage::BLOCK) {
            result.images.push(parse_nested_fields(child, file)?);
        } else if child.kind.eq_ignore_ascii_case(ShellMenuSchemeLine::BLOCK) {
            result.lines.push(parse_nested_fields(child, file)?);
        } else {
            return Err(ParseError::UnknownField {
                block: "ShellMenuScheme".to_owned(),
                field: child.kind.clone(),
                file: file.to_owned(),
                line: child.line,
            }
            .into());
        }
    }
    Ok(result)
}
