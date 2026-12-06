//! `Animation` blocks: 2D UI animation templates.
//!
//! Ported from: `Core/GameEngine/Source/Common/INI/INIAnimation.cpp` (`INI::parseAnim2DDefinition`)
//! and `Core/GameEngine/Source/GameClient/System/Anim2D.cpp` (`Anim2DTemplate::s_anim2DFieldParseTable`,
//! `parseNumImages`, `parseImage`, `parseImageSequence`).
//!
//! Upstream stores image pointers resolved through `TheMappedImageCollection`. This port keeps the
//! mapped-image names, because the collection is loaded by `sage-ui` callers after parsing.
//! Ordering rules match upstream: `NumberImages` must come before `Image` or `ImageSequence`, and
//! the images may not exceed the declared frame count.

use sage_ini::block::{FieldSpec, IniBlockDef};
use sage_ini::value::{FieldError, IniEnum, parse_bool, parse_symbol, parse_text, parse_uint};

/// Playback mode of a 2D animation (`Anim2DMode` in `Anim2D.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anim2DMode {
    /// No mode; upstream `ANIM_2D_INVALID`, written `NONE`.
    Invalid,
    /// Play once from the first frame.
    Once,
    /// Play once from the last frame.
    OnceBackwards,
    /// Loop forwards (the upstream default).
    #[default]
    Loop,
    /// Loop backwards.
    LoopBackwards,
    /// Bounce forwards and back.
    PingPong,
    /// Bounce starting backwards.
    PingPongBackwards,
}

impl IniEnum for Anim2DMode {
    const KIND: &'static str = "animation mode";

    const NAMES: &'static [(&'static str, Self)] = &[
        ("NONE", Self::Invalid),
        ("ONCE", Self::Once),
        ("ONCE_BACKWARDS", Self::OnceBackwards),
        ("LOOP", Self::Loop),
        ("LOOP_BACKWARDS", Self::LoopBackwards),
        ("PING_PONG", Self::PingPong),
        ("PING_PONG_BACKWARDS", Self::PingPongBackwards),
    ];
}

/// One `Animation` template.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Anim2DTemplateDefinition {
    /// Declared frame count from `NumberImages`; `None` until it is parsed.
    pub frame_count: Option<u32>,
    /// Mapped-image names in frame order.
    pub images: Vec<String>,
    /// Playback mode.
    pub animation_mode: Anim2DMode,
    /// Logic frames between animation steps (`AnimationDelay`, converted from milliseconds).
    pub frames_between_updates: u16,
    /// Whether playback starts at a random frame.
    pub randomize_start_frame: bool,
}

impl IniBlockDef for Anim2DTemplateDefinition {
    const BLOCK: &'static str = "Animation";

    const FIELDS: &'static [FieldSpec<Self>] = &[
        FieldSpec {
            name: "NumberImages",
            set: |target, values| {
                let count = parse_uint(values)?;
                if count < 1 {
                    return Err(FieldError::Invalid(
                        "animations must have 1 or more frames".to_owned(),
                    ));
                }
                target.frame_count = Some(count);
                target.images.clear();
                Ok(())
            },
        },
        FieldSpec {
            name: "Image",
            set: |target, values| {
                let name = parse_text(values)?;
                push_image(target, name)
            },
        },
        FieldSpec {
            name: "ImageSequence",
            set: |target, values| {
                let base = parse_text(values)?;
                let count = require_frame_count(target)?;
                // Upstream stores each frame in the next free slot and drops overflow silently. This
                // port rejects a sequence mixed with other images instead, so no frame is lost.
                if !target.images.is_empty() {
                    return Err(FieldError::Invalid(format!(
                        "image sequence '{base}' must be the only image source"
                    )));
                }
                for frame in 0..count {
                    target.images.push(format!("{base}{frame:03}"));
                }
                Ok(())
            },
        },
        FieldSpec {
            name: "AnimationMode",
            set: |target, values| {
                target.animation_mode = parse_symbol(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "AnimationDelay",
            set: |target, values| {
                target.frames_between_updates = delay_frames(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "RandomizeStartFrame",
            set: |target, values| {
                target.randomize_start_frame = parse_bool(values)?;
                Ok(())
            },
        },
    ];
}

fn require_frame_count(target: &Anim2DTemplateDefinition) -> Result<u32, FieldError> {
    target.frame_count.ok_or_else(|| {
        FieldError::Invalid(
            "NumberImages must be declared before Image or ImageSequence".to_owned(),
        )
    })
}

fn push_image(target: &mut Anim2DTemplateDefinition, name: String) -> Result<(), FieldError> {
    let count = require_frame_count(target)?;
    if target.images.len() >= count as usize {
        return Err(FieldError::Invalid(format!(
            "more images than the {count} declared by NumberImages"
        )));
    }
    target.images.push(name);
    Ok(())
}

/// Converts `AnimationDelay` milliseconds to frames, rounding up like `WWMath::Ceilf`.
fn delay_frames(values: &[String]) -> Result<u16, FieldError> {
    let milliseconds = parse_uint(values)?;
    let frames = (u64::from(milliseconds) * u64::from(sage_ini::value::LOGIC_FRAMES_PER_SECOND)
        + 999)
        / 1000;
    u16::try_from(frames).map_err(|_| FieldError::Range {
        value: f64::from(milliseconds),
        min: 0.0,
        max: f64::from(u16::MAX),
    })
}

#[cfg(test)]
mod tests {
    use sage_ini::block::parse_block;

    use super::*;

    fn parse(source: &str) -> Result<Anim2DTemplateDefinition, sage_ini::block::ParseError> {
        let document = sage_ini::parse_ini(source, "test.ini").expect("tokenizes");
        parse_block(&document.blocks[0])
    }

    #[test]
    fn sequence_expands_numbered_images_after_the_frame_count() {
        let anim = parse(
            "Animation Blink\nNumberImages = 3\nImageSequence = BlinkFrame\nAnimationMode = PING_PONG\nAnimationDelay = 100\nRandomizeStartFrame = Yes\nEnd\n",
        )
        .unwrap();
        assert_eq!(
            anim.images,
            ["BlinkFrame000", "BlinkFrame001", "BlinkFrame002"]
        );
        assert_eq!(anim.animation_mode, Anim2DMode::PingPong);
        assert_eq!(anim.frames_between_updates, 3);
        assert!(anim.randomize_start_frame);
    }

    #[test]
    fn images_need_a_frame_count_and_stay_within_it() {
        assert!(parse("Animation A\nImage = X\nEnd\n").is_err());
        assert!(parse("Animation A\nNumberImages = 1\nImage = X\nImage = Y\nEnd\n").is_err());
        assert!(parse("Animation A\nNumberImages = 0\nEnd\n").is_err());
    }
}
