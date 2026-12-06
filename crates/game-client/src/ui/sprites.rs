//! Mapped-image and solid-color sprite construction for retained WND windows.

use std::cell::RefCell;
use std::collections::BTreeMap;

use sage_render::{RenderError, SpriteBatch, SpriteQuad};
use sage_ui::{
    ColorRgba, DrawData, FontConfiguration, FontKey, FontLibrary, MappedImageCollection,
    TextLayoutOptions, WindowBounds,
};

/// Atlas geometry resolved for one mapped image during a background pass.
///
/// The retained background pass resolves mapped images before the control pass
/// runs, but the control pass receives no [`MappedImageCollection`] of its own.
/// Caching the resolved geometry lets authored gadget artwork reuse the exact
/// atlas region (including `ImageRect` UVs and rotation) that the background
/// pass already looked up for the same image name.
#[derive(Debug, Clone)]
pub(super) struct CachedImage {
    /// Mounted virtual texture path.
    pub texture: String,
    /// Logical display size in pixels.
    pub size: [f32; 2],
    /// Corner UVs in TL, TR, BL, BR order, honoring `ROTATED_90_CLOCKWISE`.
    pub uv_corners: [[f32; 2]; 4],
}

thread_local! {
    static IMAGE_GEOMETRY: RefCell<BTreeMap<String, CachedImage>> =
        const { RefCell::new(BTreeMap::new()) };
}

fn remember_image(image: &sage_ui::MappedImage, command: &sage_ui::ImageDrawCommand) {
    IMAGE_GEOMETRY.with(|cache| {
        let mut cache = cache.borrow_mut();
        let key = image.name.to_ascii_lowercase();
        cache.entry(key).or_insert_with(|| CachedImage {
            texture: command.texture.clone(),
            size: command.size,
            uv_corners: command.uv_corners,
        });
    });
}

/// Returns geometry previously resolved for a mapped image name.
#[must_use]
pub(super) fn cached_image(name: &str) -> Option<CachedImage> {
    IMAGE_GEOMETRY.with(|cache| cache.borrow().get(&name.to_ascii_lowercase()).cloned())
}

/// Pushes one cached mapped image into an explicit pixel rectangle.
///
/// Returns `false` when the image was never resolved by a background pass, so
/// callers can fall back to procedural visuals.
#[allow(clippy::cast_precision_loss)]
pub(super) fn push_cached_image(
    batches: &mut Vec<UiSpriteBatch>,
    image: &str,
    position: [f32; 2],
    size: [f32; 2],
    opacity: f32,
) -> Result<bool, RenderError> {
    let Some(cached) = cached_image(image) else {
        return Ok(false);
    };
    if size[0] <= 0.0 || size[1] <= 0.0 {
        return Ok(true);
    }
    let alpha = opacity.clamp(0.0, 1.0);
    batch_for_texture(batches, Some(&cached.texture)).push_with_uvs(
        SpriteQuad {
            position,
            size,
            uv_min: [cached.uv_corners[0][0], cached.uv_corners[0][1]],
            uv_max: [cached.uv_corners[3][0], cached.uv_corners[3][1]],
            color: [1.0, 1.0, 1.0, alpha],
        },
        cached.uv_corners,
    )?;
    Ok(true)
}

/// One contiguous set of WND sprites sharing a single texture binding.
#[derive(Debug, Default)]
pub struct UiSpriteBatch {
    /// Mounted virtual texture path, or None for solid-color quads.
    pub texture: Option<String>,
    /// Pixel-space quads in their original draw order.
    pub batch: SpriteBatch,
}

fn batch_for_texture<'a>(
    batches: &'a mut Vec<UiSpriteBatch>,
    texture: Option<&str>,
) -> &'a mut SpriteBatch {
    let matches_last = batches
        .last()
        .is_some_and(|batch| batch.texture.as_deref() == texture);
    if !matches_last {
        batches.push(UiSpriteBatch {
            texture: texture.map(str::to_owned),
            batch: SpriteBatch::default(),
        });
    }
    &mut batches.last_mut().expect("batch was just inserted").batch
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn push_window_draw_data(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: sage_ui::WindowBounds,
    draw: &DrawData,
    draw_border: bool,
    images: &MappedImageCollection,
    opacity: f32,
) -> Result<(), RenderError> {
    let x = bounds.x as f32;
    let y = bounds.y as f32;
    let width = bounds.width as f32;
    let height = bounds.height as f32;

    let mapped_image = images.get(&draw.image);
    let mut color = rgba_color(draw.color);
    color[3] *= opacity.clamp(0.0, 1.0);
    if let Some(image) = mapped_image {
        let command = image.draw_command(x, y, color);
        remember_image(image, &command);
        let texture_batch = batch_for_texture(batches, Some(&command.texture));
        texture_batch.push_with_uvs(
            SpriteQuad {
                position: [x, y],
                size: [width, height],
                uv_min: command.uv_min,
                uv_max: command.uv_max,
                color: command.color,
            },
            command.uv_corners,
        )?;
    } else if color[3] > 0.0 {
        batch_for_texture(batches, None).push(SpriteQuad {
            position: [x, y],
            size: [width, height],
            uv_min: [0.0, 0.0],
            uv_max: [1.0, 1.0],
            color,
        })?;
    }

    let mut border = if draw_border {
        rgba_color(draw.border_color)
    } else {
        [0.0; 4]
    };
    border[3] *= opacity.clamp(0.0, 1.0);
    if border[3] > 0.0 {
        let batch = batch_for_texture(batches, None);
        push_solid_quad(batch, [x, y], [width, 1.0_f32.min(height)], border)?;
        if height > 1.0 {
            push_solid_quad(batch, [x, y + height - 1.0], [width, 1.0], border)?;
        }
        if height > 2.0 {
            push_solid_quad(
                batch,
                [x, y + 1.0],
                [1.0_f32.min(width), height - 2.0],
                border,
            )?;
            if width > 1.0 {
                push_solid_quad(
                    batch,
                    [x + width - 1.0, y + 1.0],
                    [1.0, height - 2.0],
                    border,
                )?;
            }
        }
    }

    Ok(())
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn push_transition_flash(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: sage_ui::WindowBounds,
    images: &MappedImageCollection,
    opacity: f32,
    flash_fill_alpha: f32,
    flash_border_alpha: f32,
    flash_gradient_alpha: f32,
) -> Result<(), RenderError> {
    let x = bounds.x as f32;
    let y = bounds.y as f32;
    let width = bounds.width as f32;
    let height = bounds.height as f32;
    let fill_alpha = flash_fill_alpha.clamp(0.0, 1.0) * opacity.clamp(0.0, 1.0);
    let outline_alpha = flash_border_alpha.clamp(0.0, 1.0) * opacity.clamp(0.0, 1.0);
    let gradient_alpha = flash_gradient_alpha.clamp(0.0, 1.0) * opacity.clamp(0.0, 1.0);
    if fill_alpha > 0.0 && gradient_alpha == 0.0 && width > 2.0 && height > 2.0 {
        let batch = batch_for_texture(batches, None);
        push_solid_quad(
            batch,
            [x + 1.0, y + 1.0],
            [width - 2.0, height - 2.0],
            [1.0, 1.0, 1.0, fill_alpha],
        )?;
    }
    if gradient_alpha > 0.0 {
        if let Some(image) = images.get("Gradient") {
            let command = image.draw_command(x, y, [1.0, 1.0, 1.0, gradient_alpha]);
            batch_for_texture(batches, Some(&command.texture)).push_with_uvs(
                SpriteQuad {
                    position: [x, y],
                    size: [width, height],
                    uv_min: command.uv_min,
                    uv_max: command.uv_max,
                    color: command.color,
                },
                command.uv_corners,
            )?;
        } else if width > 0.0 && height > 0.0 {
            batch_for_texture(batches, None).push(SpriteQuad {
                position: [x, y],
                size: [width, height],
                uv_min: [0.0, 0.0],
                uv_max: [1.0, 1.0],
                color: [1.0, 1.0, 1.0, gradient_alpha],
            })?;
        }
    }
    if outline_alpha > 0.0 {
        let color = [1.0, 1.0, 1.0, outline_alpha];
        let batch = batch_for_texture(batches, None);
        push_solid_quad(batch, [x, y], [width, 1.0_f32.min(height)], color)?;
        if height > 1.0 {
            push_solid_quad(batch, [x, y + height - 1.0], [width, 1.0], color)?;
        }
        if height > 2.0 {
            push_solid_quad(
                batch,
                [x, y + 1.0],
                [1.0_f32.min(width), height - 2.0],
                color,
            )?;
            if width > 1.0 {
                push_solid_quad(
                    batch,
                    [x + width - 1.0, y + 1.0],
                    [1.0, height - 2.0],
                    color,
                )?;
            }
        }
    }
    Ok(())
}

#[allow(clippy::cast_precision_loss)]
pub(super) fn push_transition_full_fade(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: sage_ui::WindowBounds,
    alpha: f32,
) -> Result<(), RenderError> {
    let alpha = alpha.clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return Ok(());
    }
    let x = bounds.x as f32;
    let y = bounds.y as f32;
    let width = bounds.width as f32;
    let height = bounds.height as f32;
    let batch = batch_for_texture(batches, None);
    push_solid_quad(batch, [x, y], [width, height], [0.0, 0.0, 0.0, alpha])?;
    let outline = [60.0 / 255.0, 60.0 / 255.0, 180.0 / 255.0, alpha];
    push_solid_quad(batch, [x, y], [width, 1.0_f32.min(height)], outline)?;
    if height > 1.0 {
        push_solid_quad(batch, [x, y + height - 1.0], [width, 1.0], outline)?;
    }
    if height > 2.0 {
        push_solid_quad(
            batch,
            [x, y + 1.0],
            [1.0_f32.min(width), height - 2.0],
            outline,
        )?;
        if width > 1.0 {
            push_solid_quad(
                batch,
                [x + width - 1.0, y + 1.0],
                [1.0, height - 2.0],
                outline,
            )?;
        }
    }
    Ok(())
}

pub(super) fn push_ui_rect_with_opacity(
    batches: &mut Vec<UiSpriteBatch>,
    position: [f32; 2],
    size: [f32; 2],
    color: ColorRgba,
    opacity: f32,
) -> Result<(), RenderError> {
    let rgba = rgba_color(with_opacity(color, opacity));
    if rgba[3] == 0.0 || size[0] <= 0.0 || size[1] <= 0.0 {
        return Ok(());
    }
    batch_for_texture(batches, None).push(SpriteQuad {
        position,
        size,
        uv_min: [0.0, 0.0],
        uv_max: [1.0, 1.0],
        color: rgba,
    })
}

fn push_solid_quad(
    batch: &mut SpriteBatch,
    position: [f32; 2],
    size: [f32; 2],
    color: [f32; 4],
) -> Result<(), RenderError> {
    batch.push(SpriteQuad {
        position,
        size,
        uv_min: [0.0, 0.0],
        uv_max: [1.0, 1.0],
        color,
    })
}

pub(super) fn with_opacity(mut color: ColorRgba, opacity: f32) -> ColorRgba {
    let alpha = (f32::from(color.a) * opacity.clamp(0.0, 1.0)).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    {
        color.a = alpha as u8;
    }
    color
}

fn rgba_color(color: sage_ui::ColorRgba) -> [f32; 4] {
    [
        f32::from(color.r) / 255.0,
        f32::from(color.g) / 255.0,
        f32::from(color.b) / 255.0,
        f32::from(color.a) / 255.0,
    ]
}

/// Stable virtual texture key used for one grayscale glyph atlas.
#[must_use]
pub fn font_texture_key(key: &FontKey) -> String {
    format!(
        "__ui_fonts/{}/{}/{}",
        key.face,
        key.point_size,
        if key.bold { "bold" } else { "regular" }
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn push_window_text(
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    text: &str,
    key: &FontKey,
    fonts: &FontLibrary,
    configuration: &FontConfiguration,
    color: ColorRgba,
    center_lines: bool,
    one_line: bool,
) -> Result<(), RenderError> {
    if text.trim().is_empty() || text.starts_with("GUI:") {
        return Ok(());
    }
    let Some(atlas) = fonts.get(key) else {
        return Ok(());
    };
    #[allow(clippy::cast_precision_loss)]
    let width = (bounds.width - 6).max(1) as f32;
    let options = TextLayoutOptions {
        max_width: (!one_line).then_some(width),
        center_lines,
        hard_wrap: configuration.use_hard_word_wrap,
    };
    let layout = atlas
        .layout_text(text, options)
        .map_err(|failure| RenderError::InvalidBatch(failure.to_string()))?;
    if layout.glyphs.is_empty() {
        return Ok(());
    }

    #[allow(clippy::cast_precision_loss)]
    let origin_x = bounds.x as f32 + 3.0;
    #[allow(clippy::cast_precision_loss)]
    let origin_y = bounds.y as f32 + ((bounds.height as f32 - layout.height).max(0.0) * 0.5);
    let tint = rgba_color(color);
    let texture = font_texture_key(key);
    let batch = batch_for_texture(batches, Some(&texture));
    for glyph in layout.glyphs {
        if glyph.size[0] <= 0.0 || glyph.size[1] <= 0.0 {
            continue;
        }
        batch.push(SpriteQuad {
            position: [origin_x + glyph.position[0], origin_y + glyph.position[1]],
            size: glyph.size,
            uv_min: glyph.uv_min,
            uv_max: glyph.uv_max,
            color: tint,
        })?;
    }
    Ok(())
}
