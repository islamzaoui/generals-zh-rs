//! The `DrawGroupInfo` block: label styling and offsets for the group-number overlay.
//!
//! Ported from: `Core/GameEngine/Source/Common/INI/INIDrawGroupInfo.cpp`
//! (`DrawGroupInfo::s_fieldParseTable`, `INI::parseDrawGroupNumberDefinition`) and the constructor
//! defaults in `Core/GameEngine/Source/GameClient/DrawGroupInfo.cpp`.
//!
//! Upstream stores each axis offset in a union of `Int` and `Real`, with a flag saying which half is
//! live. [`DrawOffset`] keeps that as one value, so the last `DrawPosition*` row written wins as it
//! does upstream.

use sage_ini::block::{FieldSpec, IniBlockDef};
use sage_ini::value::{parse_bool, parse_int, parse_percent, parse_rgba, parse_text};

/// One axis of the group-number label offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DrawOffset {
    /// Offset in pixels (`DrawPosition{X,Y}Pixel`).
    Pixel(i32),
    /// Offset as a fraction of the health-bar width (`DrawPosition{X,Y}Percent`, parsed from `%`).
    Percent(f32),
}

/// The `DrawGroupInfo` definition.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawGroupInfo {
    /// Font family for the label (`FontName`).
    pub font_name: String,
    /// Font point size (`FontSize`).
    pub font_size: i32,
    /// Whether the label font is bold (`FontIsBold`).
    pub font_is_bold: bool,
    /// Use the owning player's color instead of `ColorForText` (`UsePlayerColor`).
    pub use_player_color: bool,
    /// Label text color as RGBA (`ColorForText`).
    pub color_for_text: [u8; 4],
    /// Drop shadow color as RGBA (`ColorForTextDropShadow`).
    pub color_for_text_drop_shadow: [u8; 4],
    /// Drop shadow offset on X (`DropShadowOffsetX`).
    pub drop_shadow_offset_x: i32,
    /// Drop shadow offset on Y (`DropShadowOffsetY`).
    pub drop_shadow_offset_y: i32,
    /// Horizontal label offset (`DrawPositionXPixel` / `DrawPositionXPercent`).
    pub draw_position_x: DrawOffset,
    /// Vertical label offset (`DrawPositionYPixel` / `DrawPositionYPercent`).
    pub draw_position_y: DrawOffset,
}

impl Default for DrawGroupInfo {
    fn default() -> Self {
        Self {
            font_name: "Arial".to_owned(),
            font_size: 10,
            font_is_bold: false,
            use_player_color: true,
            color_for_text: [255, 255, 255, 255],
            color_for_text_drop_shadow: [0, 0, 0, 255],
            drop_shadow_offset_x: -1,
            drop_shadow_offset_y: -1,
            draw_position_x: DrawOffset::Percent(-0.05),
            draw_position_y: DrawOffset::Pixel(-10),
        }
    }
}

impl IniBlockDef for DrawGroupInfo {
    const BLOCK: &'static str = "DrawGroupInfo";
    const FIELDS: &'static [FieldSpec<Self>] = &[
        FieldSpec {
            name: "UsePlayerColor",
            set: |target, values| {
                target.use_player_color = parse_bool(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "ColorForText",
            set: |target, values| {
                target.color_for_text = parse_rgba(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "ColorForTextDropShadow",
            set: |target, values| {
                target.color_for_text_drop_shadow = parse_rgba(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "FontName",
            set: |target, values| {
                target.font_name = parse_text(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "FontSize",
            set: |target, values| {
                target.font_size = parse_int(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "FontIsBold",
            set: |target, values| {
                target.font_is_bold = parse_bool(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "DropShadowOffsetX",
            set: |target, values| {
                target.drop_shadow_offset_x = parse_int(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "DropShadowOffsetY",
            set: |target, values| {
                target.drop_shadow_offset_y = parse_int(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "DrawPositionXPixel",
            set: |target, values| {
                target.draw_position_x = DrawOffset::Pixel(parse_int(values)?);
                Ok(())
            },
        },
        FieldSpec {
            name: "DrawPositionXPercent",
            set: |target, values| {
                target.draw_position_x = DrawOffset::Percent(parse_percent(values)?);
                Ok(())
            },
        },
        FieldSpec {
            name: "DrawPositionYPixel",
            set: |target, values| {
                target.draw_position_y = DrawOffset::Pixel(parse_int(values)?);
                Ok(())
            },
        },
        FieldSpec {
            name: "DrawPositionYPercent",
            set: |target, values| {
                target.draw_position_y = DrawOffset::Percent(parse_percent(values)?);
                Ok(())
            },
        },
    ];
}
