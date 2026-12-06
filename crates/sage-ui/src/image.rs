//! `MappedImage` atlas regions and the engine image collection.
//!
//! Ported from Core/GameEngine/Source/GameClient/System/Image.cpp,
//! Image.h, and Core/GameEngine/Source/Common/INI/INIMappedImage.cpp.

// Pixel and metric extents are small integers, well inside f32's exact integer range.
#![allow(clippy::cast_precision_loss)]

use std::collections::BTreeMap;

/// Pixel rectangle in an atlas texture, using inclusive left/top and exclusive right/bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageRect {
    /// Left source pixel.
    pub left: i32,
    /// Top source pixel.
    pub top: i32,
    /// Right source edge.
    pub right: i32,
    /// Bottom source edge.
    pub bottom: i32,
}

impl ImageRect {
    /// Returns the unrotated source width and height.
    #[must_use]
    pub fn size(self) -> [u32; 2] {
        [
            u32::try_from(self.right - self.left).unwrap_or(0),
            u32::try_from(self.bottom - self.top).unwrap_or(0),
        ]
    }
}

/// Image status flags matching `ImageStatus` in the upstream image subsystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MappedImageStatus(u32);

impl MappedImageStatus {
    /// Source atlas region is rotated 90 degrees clockwise.
    pub const ROTATED_90_CLOCKWISE: Self = Self(1 << 0);
    /// The image resource carries raw texture data instead of a file reference.
    pub const RAW_TEXTURE: Self = Self(1 << 1);

    /// Builds status flags from the names accepted by the image INI parser.
    #[must_use]
    pub fn from_names(names: &[String]) -> Self {
        let mut status = Self::default();
        for name in names {
            if name.eq_ignore_ascii_case("ROTATED_90_CLOCKWISE") {
                status.insert(Self::ROTATED_90_CLOCKWISE);
            } else if name.eq_ignore_ascii_case("RAW_TEXTURE") {
                status.insert(Self::RAW_TEXTURE);
            }
        }
        status
    }

    /// Returns true when all bits in flags are present.
    #[must_use]
    pub const fn contains(self, flags: Self) -> bool {
        self.0 & flags.0 == flags.0
    }

    /// Adds another status bitset.
    pub fn insert(&mut self, flags: Self) {
        self.0 |= flags.0;
    }
}

/// A named image region within a texture atlas.
#[derive(Debug, Clone, PartialEq)]
pub struct MappedImage {
    /// Stable case-insensitive image name.
    pub name: String,
    /// Texture or asset name containing the image.
    pub texture: String,
    /// Full texture dimensions in pixels.
    pub texture_size: [u32; 2],
    /// Pixel rectangle in the source texture.
    pub source: ImageRect,
    /// Normalized source UV rectangle.
    pub uv_min: [f32; 2],
    /// Normalized source UV rectangle.
    pub uv_max: [f32; 2],
    /// Logical display dimensions; rotated atlas entries swap width and height.
    pub image_size: [u32; 2],
    /// Original `ImageStatus` flags.
    pub status: MappedImageStatus,
}

/// Errors produced while constructing or registering mapped images.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MappedImageError {
    /// The image name or texture name is empty.
    #[error("mapped image name and texture must be non-empty")]
    EmptyName,
    /// The source texture has a zero dimension.
    #[error("mapped image texture dimensions must be positive")]
    InvalidTextureSize,
    /// The source rectangle is empty, inverted, negative, or outside the texture.
    #[error("mapped image source rectangle is outside its texture")]
    InvalidSourceRect,
    /// A mapped image name was already registered.
    #[error("mapped image {0:?} is already registered")]
    DuplicateName(String),
}

/// Renderer-neutral image draw request.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageDrawCommand {
    /// Name of the texture to bind.
    pub texture: String,
    /// Top-left position in display pixels.
    pub position: [f32; 2],
    /// Logical image dimensions in display pixels.
    pub size: [f32; 2],
    /// Top-left atlas coordinate.
    pub uv_min: [f32; 2],
    /// Bottom-right atlas coordinate.
    pub uv_max: [f32; 2],
    /// Atlas coordinate for each displayed corner: TL, TR, BL, BR.
    pub uv_corners: [[f32; 2]; 4],
    /// RGBA tint.
    pub color: [f32; 4],
    /// Source atlas region is rotated 90 degrees clockwise.
    pub rotated_clockwise: bool,
}

impl MappedImage {
    /// Creates an image and computes UVs and display dimensions from its source rectangle.
    ///
    /// # Errors
    ///
    /// Returns [`MappedImageError::EmptyName`] when the name or texture path is blank,
    /// [`MappedImageError::InvalidTextureSize`] when a texture dimension is zero, and
    /// [`MappedImageError::InvalidSourceRect`] when the source rectangle is empty or
    /// falls outside the texture.
    pub fn new(
        name: impl Into<String>,
        texture: impl Into<String>,
        texture_size: [u32; 2],
        source: ImageRect,
        status: MappedImageStatus,
    ) -> Result<Self, MappedImageError> {
        let name = name.into();
        let texture = texture.into();
        if name.trim().is_empty() || texture.trim().is_empty() {
            return Err(MappedImageError::EmptyName);
        }
        if texture_size[0] == 0 || texture_size[1] == 0 {
            return Err(MappedImageError::InvalidTextureSize);
        }
        if source.left < 0
            || source.top < 0
            || source.right <= source.left
            || source.bottom <= source.top
            || u32::try_from(source.right).map_or(true, |right| right > texture_size[0])
            || u32::try_from(source.bottom).map_or(true, |bottom| bottom > texture_size[1])
        {
            return Err(MappedImageError::InvalidSourceRect);
        }

        let unrotated_size = source.size();
        let image_size = if status.contains(MappedImageStatus::ROTATED_90_CLOCKWISE) {
            [unrotated_size[1], unrotated_size[0]]
        } else {
            unrotated_size
        };
        let uv_min = [
            source.left as f32 / texture_size[0] as f32,
            source.top as f32 / texture_size[1] as f32,
        ];
        let uv_max = [
            source.right as f32 / texture_size[0] as f32,
            source.bottom as f32 / texture_size[1] as f32,
        ];
        Ok(Self {
            name,
            texture,
            texture_size,
            source,
            uv_min,
            uv_max,
            image_size,
            status,
        })
    }

    /// Builds a sprite-ready command at a display position.
    #[must_use]
    pub fn draw_command(&self, x: f32, y: f32, color: [f32; 4]) -> ImageDrawCommand {
        let [left, top] = self.uv_min;
        let [right, bottom] = self.uv_max;
        let rotated = self
            .status
            .contains(MappedImageStatus::ROTATED_90_CLOCKWISE);
        let uv_corners = if rotated {
            [[right, top], [right, bottom], [left, top], [left, bottom]]
        } else {
            [[left, top], [right, top], [left, bottom], [right, bottom]]
        };
        ImageDrawCommand {
            texture: self.texture.clone(),
            position: [x, y],
            size: [self.image_size[0] as f32, self.image_size[1] as f32],
            uv_min: self.uv_min,
            uv_max: self.uv_max,
            uv_corners,
            color,
            rotated_clockwise: rotated,
        }
    }
}

/// Case-insensitive, non-overridable collection of mapped images.
#[derive(Debug, Default)]
pub struct MappedImageCollection {
    images: BTreeMap<String, MappedImage>,
}

impl MappedImageCollection {
    /// Inserts an image. The upstream image collection does not allow overrides.
    ///
    /// # Errors
    ///
    /// Returns [`MappedImageError::DuplicateName`] when an image with the same name is
    /// already stored.
    pub fn insert(&mut self, image: MappedImage) -> Result<(), MappedImageError> {
        let key = image.name.to_ascii_lowercase();
        if self.images.contains_key(&key) {
            return Err(MappedImageError::DuplicateName(image.name));
        }
        self.images.insert(key, image);
        Ok(())
    }

    /// Finds an image by a case-insensitive name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&MappedImage> {
        self.images.get(&name.to_ascii_lowercase())
    }

    /// Returns image definitions in stable name order.
    pub fn iter(&self) -> impl Iterator<Item = &MappedImage> {
        self.images.values()
    }

    /// Returns the number of registered images.
    #[must_use]
    pub fn len(&self) -> usize {
        self.images.len()
    }

    /// Returns true when the collection is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    /// Releases all mapped-image definitions.
    pub fn clear(&mut self) {
        self.images.clear();
    }
}
