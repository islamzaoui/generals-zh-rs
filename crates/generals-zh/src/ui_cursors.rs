//! Mouse.ini cursor loading and native Winit custom-cursor presentation.

use std::collections::BTreeMap;
use std::time::Duration;

use game_logic::ini::{
    block::parse_document,
    tables::mouse::MouseCursor as MouseCursorDefinition,
};
use sage_ini::{IniPreprocessor, parse_preprocessed};
use sage_render::decode_tga;
use sage_ui::{CursorAnimation, CursorDefinition};
use sage_vfs::{VirtualFileSystem, normalize_vfs_path};
use tracing::{debug, warn};
use winit::{
    event_loop::ActiveEventLoop,
    window::{CustomCursor, Window},
};

struct CursorImage {
    width: u16,
    height: u16,
    rgba: Vec<u8>,
    hot_spot: [u16; 2],
}

struct CursorResource {
    animation: CursorAnimation,
    frames: BTreeMap<usize, CursorImage>,
}

/// Loaded 2D cursor animations, with lazily-created platform cursor handles.
#[derive(Default)]
pub struct UiCursorAssets {
    cursors: BTreeMap<String, CursorResource>,
    active: Option<String>,
    native: BTreeMap<(String, usize), CustomCursor>,
    last_applied: Option<(String, usize)>,
}

impl UiCursorAssets {
    /// Reads Mouse.ini and decodes all available TGA cursor frame sequences.
    #[must_use]
    pub fn load(vfs: &VirtualFileSystem) -> Self {
        let Some(path) = vfs
            .virtual_paths()
            .find(|path| path.ends_with("/mouse.ini") || path == &"mouse.ini")
        else {
            warn!("No Mouse.ini was found in the mounted game assets");
            return Self::default();
        };
        let Some(bytes) = vfs.read(path).ok().flatten() else {
            warn!(path, "Could not read Mouse.ini");
            return Self::default();
        };
        let source = String::from_utf8_lossy(&bytes);
        let expanded = match IniPreprocessor::default().preprocess_with_loader(
            path,
            &source,
            |include| {
                vfs.read(include)
                    .map(|bytes| bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
                    .map_err(|failure| failure.to_string())
            },
        ) {
            Ok(expanded) => expanded,
            Err(failure) => {
                warn!(path, %failure, "Could not preprocess Mouse.ini");
                return Self::default();
            }
        };
        let document = match parse_preprocessed(&expanded) {
            Ok(document) => document,
            Err(failure) => {
                warn!(path, %failure, "Could not parse Mouse.ini");
                return Self::default();
            }
        };
        let definitions = match parse_document::<MouseCursorDefinition>(&document) {
            Ok(definitions) => definitions,
            Err(failure) => {
                warn!(path, %failure, "Could not parse Mouse cursor definitions");
                return Self::default();
            }
        };

        let mut assets = Self::default();
        for definition in definitions {
            let Some(name) = definition.name else {
                continue;
            };
            let cursor = definition.value;
            let animation = match CursorAnimation::new(CursorDefinition {
                name: name.clone(),
                cursor_text: cursor.cursor_text,
                cursor_text_color: cursor.cursor_text_color,
                cursor_text_drop_color: cursor.cursor_text_drop_color,
                w3d_model: cursor.w3d_model,
                w3d_anim: cursor.w3d_anim,
                w3d_scale: cursor.w3d_scale,
                texture: cursor.texture,
                image: cursor.image,
                hot_spot: cursor.hot_spot,
                frames: usize::try_from(cursor.frames.max(1)).unwrap_or(1),
                fps: cursor.fps,
                looping: cursor.loop_animation,
                directions: usize::try_from(cursor.directions.max(1)).unwrap_or(1),
            }) {
                Ok(animation) => animation,
                Err(failure) => {
                    warn!(cursor = name, %failure, "Skipping invalid mouse cursor");
                    continue;
                }
            };

            let mut frames = BTreeMap::new();
            for index in 0..animation.definition().frames {
                let requested = animation.texture_file(index);
                let Some(texture_path) = resolve_cursor_texture(vfs, &requested) else {
                    continue;
                };
                let Some(encoded) = vfs.read(&texture_path).ok().flatten() else {
                    continue;
                };
                let decoded = match decode_tga(&encoded) {
                    Ok(image) => image,
                    Err(failure) => {
                        warn!(cursor = name, path = texture_path, %failure, "Could not decode cursor TGA");
                        continue;
                    }
                };
                let Some(mip) = decoded.mips.first() else {
                    continue;
                };
                let (Ok(width), Ok(height)) =
                    (u16::try_from(mip.width), u16::try_from(mip.height))
                else {
                    continue;
                };
                if width == 0 || height == 0 {
                    continue;
                }
                let hot_spot = animation.definition().hot_spot;
                let hot_spot = [
                    u16::try_from(hot_spot[0].clamp(0, i32::from(width) - 1)).unwrap_or(0),
                    u16::try_from(hot_spot[1].clamp(0, i32::from(height) - 1)).unwrap_or(0),
                ];
                frames.insert(
                    index,
                    CursorImage {
                        width,
                        height,
                        rgba: mip.data.clone(),
                        hot_spot,
                    },
                );
            }
            if !frames.is_empty() {
                assets.cursors.insert(
                    name.to_ascii_lowercase(),
                    CursorResource { animation, frames },
                );
            }
        }

        assets.active = ["arrow", "normal", "default"]
            .into_iter()
            .find(|name| assets.cursors.contains_key(*name))
            .map(str::to_owned)
            .or_else(|| assets.cursors.keys().next().cloned());
        debug!(
            cursor_count = assets.cursors.len(),
            active = ?assets.active,
            "2D mouse cursors loaded"
        );
        assets
    }

    /// Selects the named Mouse.ini cursor when its 2D resources are available.
    pub fn set_active(&mut self, name: &str) -> bool {
        let key = name.to_ascii_lowercase();
        if !self.cursors.contains_key(&key) {
            return false;
        }
        if self.active.as_deref() != Some(&key) {
            self.active = Some(key);
            self.last_applied = None;
        }
        true
    }

    /// Applies the current animated frame using Winit's active event-loop cursor API.
    pub fn apply(
        &mut self,
        event_loop: &ActiveEventLoop,
        window: &Window,
        elapsed: Duration,
    ) {
        let Some(name) = self.active.clone() else {
            return;
        };
        let Some(resource) = self.cursors.get(&name) else {
            return;
        };
        let frame = resource.animation.frame_at(elapsed);
        let frame_index = if resource.frames.contains_key(&frame.index) {
            frame.index
        } else if let Some(first) = resource.frames.keys().next() {
            *first
        } else {
            return;
        };
        let key = (name.clone(), frame_index);
        if self.last_applied.as_ref() == Some(&key) {
            return;
        }

        if !self.native.contains_key(&key) {
            let Some(image) = resource.frames.get(&frame_index) else {
                return;
            };
            let source = match CustomCursor::from_rgba(
                image.rgba.clone(),
                image.width,
                image.height,
                image.hot_spot[0],
                image.hot_spot[1],
            ) {
                Ok(source) => source,
                Err(failure) => {
                    warn!(cursor = name, %failure, "Could not create native custom cursor");
                    return;
                }
            };
            self.native.insert(key.clone(), event_loop.create_custom_cursor(source));
        }
        if let Some(cursor) = self.native.get(&key) {
            window.set_cursor(cursor.clone());
            self.last_applied = Some(key);
        }
    }
}

fn resolve_cursor_texture(vfs: &VirtualFileSystem, requested: &str) -> Option<String> {
    let normalized = normalize_vfs_path(requested);
    if vfs.exists(&normalized) {
        return Some(normalized);
    }
    let filename = normalized.rsplit('/').next()?;
    vfs.virtual_paths()
        .find(|path| {
            path.rsplit('/')
                .next()
                .is_some_and(|entry| entry.eq_ignore_ascii_case(filename))
        })
        .map(str::to_owned)
}
