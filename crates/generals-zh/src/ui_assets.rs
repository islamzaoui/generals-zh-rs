//! Mounted mapped-image definitions and their CPU/GPU texture resources.

use std::collections::BTreeMap;

use game_client::{GameClientRenderer, font_texture_key};
use sage_ini::{
    ControlBarSchemeDefinition, IniPreprocessor, control_bar_schemes_from_document, parse_document,
    parse_preprocessed, select_control_bar_scheme,
};
use sage_render::{GpuTexture, TextureError, TextureImage, decode_dds, decode_tga};
use sage_ui::ini::mapped_image::MappedImageDefinition;
use sage_ui::{
    FontKey, GlyphAtlas, ImageRect, MappedImage, MappedImageCollection, MappedImageStatus,
};
use sage_vfs::{VirtualFileSystem, normalize_vfs_path};
use tracing::{debug, warn};

#[cfg(test)]
mod tests;

/// Image collection and decoded/uploaded texture resources for the UI runtime.
#[derive(Default)]
pub struct UiImageAssets {
    images: MappedImageCollection,
    decoded_textures: BTreeMap<String, TextureImage>,
    gpu_textures: BTreeMap<String, GpuTexture>,
    control_bar_schemes: Vec<ControlBarSchemeDefinition>,
}

impl UiImageAssets {
    /// Loads every mounted `MappedImages/*.ini` definition and its referenced textures.
    ///
    /// Invalid individual files, definitions, or textures are logged and skipped so a
    /// missing optional UI resource does not prevent the game window from opening.
    #[must_use]
    pub fn load(vfs: &VirtualFileSystem) -> Self {
        let mut assets = Self::default();
        let files = vfs
            .virtual_paths()
            .filter(|path| {
                path.to_ascii_lowercase().ends_with(".ini")
                    && path
                        .split('/')
                        .any(|component| component.eq_ignore_ascii_case("mappedimages"))
            })
            .map(str::to_owned)
            .collect::<Vec<_>>();

        for file in files {
            if let Err(failure) = assets.load_definition_file(vfs, &file) {
                warn!(path = file, %failure, "Could not load mapped-image definitions");
            }
        }

        let mut scheme_files = vfs
            .virtual_paths()
            .filter(|path| {
                path.to_ascii_lowercase().ends_with(".ini")
                    && path
                        .split('/')
                        .any(|component| component.eq_ignore_ascii_case("controlbarscheme"))
            })
            .map(str::to_owned)
            .collect::<Vec<_>>();
        // Upstream loads Default/ControlBarScheme before ControlBarScheme, preserving the
        // default definitions as the first match when a later file repeats a scheme.
        scheme_files.sort_by_key(|path| !is_default_control_bar_scheme_path(path));
        for file in scheme_files {
            if let Err(failure) = assets.load_control_bar_scheme_file(vfs, &file) {
                warn!(path = file, %failure, "Could not load control-bar schemes");
            }
        }

        info_image_assets(assets.images.len(), assets.decoded_textures.len());
        assets
    }

    /// Returns the case-insensitive mapped-image collection consumed by `GameClientUi`.
    #[must_use]
    pub const fn images(&self) -> &MappedImageCollection {
        &self.images
    }

    /// Returns the selected `ControlBarScheme` for a player side and compact-layout mode.
    #[must_use]
    #[allow(dead_code)]
    pub fn control_bar_scheme(
        &self,
        player_side: &str,
        use_small: bool,
    ) -> Option<&ControlBarSchemeDefinition> {
        select_control_bar_scheme(&self.control_bar_schemes, player_side, use_small)
    }

    /// Resolves the selected scheme's `GenArrow` field to a mounted mapped-image definition.
    #[must_use]
    #[allow(dead_code)]
    pub fn control_bar_arrow(&self, player_side: &str, use_small: bool) -> Option<&MappedImage> {
        self.control_bar_scheme(player_side, use_small)
            .and_then(|scheme| scheme.gen_arrow.as_deref())
            .and_then(|name| self.images.get(name))
    }

    /// Resolves the selected scheme's `GenArrow` and converts its atlas entry to UI transition data.
    #[must_use]
    #[allow(dead_code)]
    pub fn control_bar_arrow_config(
        &self,
        player_side: &str,
        use_small: bool,
    ) -> Option<game_client::ControlBarArrowImage> {
        self.control_bar_arrow(player_side, use_small)
            .and_then(game_client::ControlBarArrowImage::from_mapped_image)
    }

    /// Returns all loaded `ControlBarScheme` definitions in upstream load order.
    #[must_use]
    #[allow(dead_code)]
    pub fn control_bar_schemes(&self) -> &[ControlBarSchemeDefinition] {
        &self.control_bar_schemes
    }

    /// Uploads decoded atlas textures for the current renderer/device.
    ///
    /// Call after each renderer initialization because GPU resources are device-owned.
    pub fn upload_gpu(&mut self, renderer: &GameClientRenderer) {
        self.gpu_textures.clear();
        for (path, image) in &self.decoded_textures {
            match renderer.renderer().upload_texture(image) {
                Ok(texture) => {
                    self.gpu_textures.insert(path.clone(), texture);
                }
                Err(failure) => {
                    warn!(path, %failure, "Could not upload UI atlas texture");
                }
            }
        }
        debug!(
            uploaded = self.gpu_textures.len(),
            decoded = self.decoded_textures.len(),
            "UI atlas textures uploaded"
        );
    }

    /// Uploads or updates a named dynamic RGBA texture.
    ///
    /// Existing same-sized RGBA textures are updated in place. A dimension change replaces
    /// the allocation, while all callers continue to resolve it through the same normalized key.
    ///
    /// # Errors
    ///
    /// Returns an error when the frame dimensions or pixel buffer are invalid or GPU upload fails.
    pub fn upload_dynamic_rgba8(
        &mut self,
        renderer: &GameClientRenderer,
        path: &str,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), String> {
        let image = TextureImage::rgba8(width, height, pixels.to_vec())
            .map_err(|failure| failure.to_string())?;
        let key = normalize_vfs_path(path);
        if let Some(existing) = self.gpu_textures.get(&key) {
            match existing.update_rgba8(renderer.renderer().queue(), width, height, pixels) {
                Ok(()) => return Ok(()),
                Err(
                    TextureError::DynamicUpdateSizeMismatch { .. }
                    | TextureError::UnsupportedDynamicUpdate,
                ) => {}
                Err(failure) => return Err(failure.to_string()),
            }
        }
        let texture = renderer
            .renderer()
            .upload_texture(&image)
            .map_err(|failure| failure.to_string())?;
        self.gpu_textures.insert(key, texture);
        Ok(())
    }

    /// Removes a dynamic texture, if it is currently uploaded.
    pub fn remove_dynamic_texture(&mut self, path: &str) {
        self.gpu_textures.remove(&normalize_vfs_path(path));
    }

    /// Looks up an uploaded texture by its normalized virtual path.
    #[must_use]
    pub fn texture(&self, path: &str) -> Option<&GpuTexture> {
        self.gpu_textures.get(&normalize_vfs_path(path))
    }

    /// Uploads one CPU glyph atlas and stores it under its stable font texture key.
    ///
    /// # Errors
    ///
    /// Returns an error when the atlas pixel buffer is invalid or GPU upload fails.
    pub fn upload_font_atlas(
        &mut self,
        renderer: &GameClientRenderer,
        key: &FontKey,
        atlas: &GlyphAtlas,
    ) -> Result<(), String> {
        let pixels = atlas.rgba8_pixels();
        let image = TextureImage::rgba8(atlas.width(), atlas.height(), pixels)
            .map_err(|failure| failure.to_string())?;
        let texture = renderer
            .renderer()
            .upload_texture(&image)
            .map_err(|failure| failure.to_string())?;
        self.gpu_textures.insert(font_texture_key(key), texture);
        Ok(())
    }

    fn load_definition_file(&mut self, vfs: &VirtualFileSystem, path: &str) -> Result<(), String> {
        let bytes = vfs
            .read(path)
            .map_err(|failure| failure.to_string())?
            .ok_or_else(|| "mapped-image file disappeared from the VFS".to_owned())?;
        let source = String::from_utf8_lossy(&bytes);
        let expanded = IniPreprocessor::default()
            .preprocess_with_loader(path, &source, |include| {
                vfs.read(include)
                    .map(|bytes| bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
                    .map_err(|failure| failure.to_string())
            })
            .map_err(|failure| failure.to_string())?;
        let document = parse_preprocessed(&expanded).map_err(|failure| failure.to_string())?;
        let definitions = parse_document::<MappedImageDefinition>(&document)
            .map_err(|failure| failure.to_string())?;

        for definition in definitions {
            let Some(name) = definition.name else {
                warn!(path, "Skipping unnamed MappedImage definition");
                continue;
            };
            self.register_definition(vfs, path, &name, &definition.value)?;
        }
        Ok(())
    }

    fn load_control_bar_scheme_file(
        &mut self,
        vfs: &VirtualFileSystem,
        path: &str,
    ) -> Result<(), String> {
        let bytes = vfs
            .read(path)
            .map_err(|failure| failure.to_string())?
            .ok_or_else(|| "control-bar scheme file disappeared from the VFS".to_owned())?;
        let source = String::from_utf8_lossy(&bytes);
        let expanded = IniPreprocessor::default()
            .preprocess_with_loader(path, &source, |include| {
                vfs.read(include)
                    .map(|bytes| bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
                    .map_err(|failure| failure.to_string())
            })
            .map_err(|failure| failure.to_string())?;
        let document = parse_preprocessed(&expanded).map_err(|failure| failure.to_string())?;
        let definitions =
            control_bar_schemes_from_document(&document).map_err(|failure| failure.to_string())?;
        self.control_bar_schemes.extend(definitions);
        Ok(())
    }

    fn register_definition(
        &mut self,
        vfs: &VirtualFileSystem,
        source: &str,
        name: &str,
        definition: &MappedImageDefinition,
    ) -> Result<(), String> {
        let texture_path = resolve_texture_path(vfs, &definition.texture)
            .unwrap_or_else(|| normalize_vfs_path(&definition.texture));
        if !self.decoded_textures.contains_key(&texture_path) {
            if let Some(bytes) = vfs
                .read(&texture_path)
                .map_err(|failure| failure.to_string())?
            {
                let decoded = decode_texture(&texture_path, &bytes)?;
                self.decoded_textures.insert(texture_path.clone(), decoded);
            } else {
                warn!(
                    image = name,
                    texture = definition.texture,
                    "MappedImage references a texture that is not mounted"
                );
            }
        }
        let texture_size = [
            u32::try_from(definition.texture_width)
                .map_err(|_| "TextureWidth must be positive".to_owned())?,
            u32::try_from(definition.texture_height)
                .map_err(|_| "TextureHeight must be positive".to_owned())?,
        ];
        let image = MappedImage::new(
            name.to_owned(),
            texture_path,
            texture_size,
            ImageRect {
                left: definition.coords[0],
                top: definition.coords[1],
                right: definition.coords[2],
                bottom: definition.coords[3],
            },
            MappedImageStatus::from_names(&definition.status),
        )
        .map_err(|failure| failure.to_string())?;
        self.images
            .insert(image)
            .map_err(|failure| format!("{source}: {failure}"))?;
        Ok(())
    }
}

fn is_default_control_bar_scheme_path(path: &str) -> bool {
    path.split('/')
        .collect::<Vec<_>>()
        .windows(3)
        .any(|components| {
            components[0].eq_ignore_ascii_case("ini")
                && components[1].eq_ignore_ascii_case("default")
                && components[2].eq_ignore_ascii_case("controlbarscheme")
        })
}

fn resolve_texture_path(vfs: &VirtualFileSystem, texture: &str) -> Option<String> {
    let requested = normalize_vfs_path(texture);
    if requested.is_empty() {
        return None;
    }
    let mut candidates = vec![requested.clone()];
    let has_extension = requested
        .rsplit('/')
        .next()
        .is_some_and(|name| name.contains('.'));
    if !has_extension {
        candidates.push(format!("{requested}.tga"));
        candidates.push(format!("{requested}.dds"));
    }
    if let Some(path) = candidates.iter().find(|candidate| vfs.exists(candidate)) {
        return Some(path.clone());
    }

    let filename = requested.rsplit('/').next()?;
    let extensions = if has_extension {
        vec![filename.to_owned()]
    } else {
        vec![format!("{filename}.tga"), format!("{filename}.dds")]
    };
    vfs.virtual_paths()
        .find(|path| {
            extensions.iter().any(|name| {
                path.rsplit('/')
                    .next()
                    .is_some_and(|entry| entry.eq_ignore_ascii_case(name))
            })
        })
        .map(str::to_owned)
}

fn decode_texture(path: &str, bytes: &[u8]) -> Result<TextureImage, String> {
    if path.to_ascii_lowercase().ends_with(".dds") {
        decode_dds(bytes).map_err(|failure| failure.to_string())
    } else {
        decode_tga(bytes)
            .or_else(|_| decode_dds(bytes))
            .map_err(|failure| failure.to_string())
    }
}

fn info_image_assets(image_count: usize, texture_count: usize) {
    tracing::info!(
        mapped_images = image_count,
        decoded_textures = texture_count,
        "Mapped-image resources loaded"
    );
}
