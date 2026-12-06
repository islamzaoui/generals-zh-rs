//! Mouse cursor definitions and deterministic 2D texture-sequence animation.
//!
//! Ported from Core/GameEngine/Source/GameClient/Input/Mouse.cpp and
//! Core/GameEngineDevice/Source/W3DDevice/GameClient/W3DMouse.cpp. The pinned
//! engine uses TGA texture sequences, not standalone RIFF ANI files.

use std::collections::BTreeMap;
use std::time::Duration;

/// Maximum 2D cursor animation frame count in the upstream W3D device.
pub const MAX_CURSOR_FRAMES: usize = 21;

/// Maximum cursor direction count in the upstream mouse interface.
pub const MAX_CURSOR_DIRECTIONS: usize = 8;

/// Definition parsed from one Mouse.ini cursor block.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorDefinition {
    /// Mouse cursor enum or symbolic name.
    pub name: String,
    /// Text shown beside the cursor.
    pub cursor_text: String,
    /// Cursor text color in RGBA order.
    pub cursor_text_color: [u8; 4],
    /// Cursor text color while dragging.
    pub cursor_text_drop_color: [u8; 4],
    /// Optional 3D model resource used by the model cursor path.
    pub w3d_model: String,
    /// Optional animation resource used by the model cursor path.
    pub w3d_anim: String,
    /// Model cursor scale.
    pub w3d_scale: f32,
    /// Base texture name without extension or frame suffix.
    pub texture: String,
    /// Optional mapped-image name used by polygon cursor mode.
    pub image: String,
    /// Hot spot in cursor-image pixels.
    pub hot_spot: [i32; 2],
    /// Number of sequential animation frames.
    pub frames: usize,
    /// Frames per second.
    pub fps: f32,
    /// Whether frame playback loops.
    pub looping: bool,
    /// Direction count used by oriented cursor variants.
    pub directions: usize,
}

/// One resolved texture frame for the current cursor animation time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorFrame {
    /// Zero-based frame index in the declared sequence.
    pub index: usize,
    /// TGA filename used by the W3D device resource loader.
    pub texture_file: String,
    /// Hot spot retained from Mouse.ini.
    pub hot_spot: [i32; 2],
}

/// Errors produced by cursor configuration and frame selection.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum CursorError {
    /// The cursor name or texture base name is empty.
    #[error("cursor name and texture must be non-empty")]
    EmptyName,
    /// The cursor frame count is outside the supported range.
    #[error("cursor frame count must be at least one")]
    InvalidFrameCount,
    /// The direction count is outside the supported range.
    #[error("cursor direction count must be between 1 and {MAX_CURSOR_DIRECTIONS}")]
    InvalidDirectionCount,
    /// The frame rate is negative or non-finite.
    #[error("cursor FPS must be finite and non-negative")]
    InvalidFps,
    /// A cursor with the same name is already registered.
    #[error("cursor {0:?} is already registered")]
    DuplicateName(String),
}

/// Validated cursor resource and frame-timing policy.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorAnimation {
    definition: CursorDefinition,
}

impl CursorAnimation {
    /// Validates Mouse.ini values using the native W3D cursor frame limits.
    ///
    /// # Errors
    ///
    /// Returns [`CursorError::EmptyName`] when the name or texture is blank,
    /// [`CursorError::InvalidFrameCount`] when there are no frames,
    /// [`CursorError::InvalidDirectionCount`] when the direction count is zero or above
    /// the supported maximum, and [`CursorError::InvalidFps`] for a negative or
    /// non-finite rate.
    pub fn new(mut definition: CursorDefinition) -> Result<Self, CursorError> {
        if definition.name.trim().is_empty() || definition.texture.trim().is_empty() {
            return Err(CursorError::EmptyName);
        }
        if definition.frames == 0 {
            return Err(CursorError::InvalidFrameCount);
        }
        if definition.directions == 0 || definition.directions > MAX_CURSOR_DIRECTIONS {
            return Err(CursorError::InvalidDirectionCount);
        }
        if !definition.fps.is_finite() || definition.fps < 0.0 {
            return Err(CursorError::InvalidFps);
        }
        // The W3D device clamps its frame array instead of rejecting long sequences.
        definition.frames = definition.frames.min(MAX_CURSOR_FRAMES);
        definition.fps = definition.fps.min(240.0);
        Ok(Self { definition })
    }

    /// Returns the validated cursor definition.
    #[must_use]
    pub const fn definition(&self) -> &CursorDefinition {
        &self.definition
    }

    /// Returns the expected TGA filename for one zero-based frame.
    ///
    /// One-frame cursors use Texture.tga; animated cursors use Texture0000.tga,
    /// Texture0001.tga, and so on, matching `W3DMouse::loadD3DCursorTextures`.
    #[must_use]
    pub fn texture_file(&self, frame_index: usize) -> String {
        if self.definition.frames == 1 {
            format!("{}.tga", self.definition.texture)
        } else {
            let frame_index = frame_index.min(self.definition.frames - 1);
            format!("{}{:04}.tga", self.definition.texture, frame_index)
        }
    }

    /// Resolves the frame selected at an elapsed playback time.
    ///
    /// A zero FPS value keeps the first frame visible. Non-looping animations
    /// remain on their last frame; looping animations wrap to the first frame.
    #[must_use]
    // `elapsed_frames` is non-negative and clamped to `usize::MAX` before each cast.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    pub fn frame_at(&self, elapsed: Duration) -> CursorFrame {
        let frame = if self.definition.frames == 1 || self.definition.fps == 0.0 {
            0
        } else {
            let elapsed_frames =
                (elapsed.as_secs_f64() * f64::from(self.definition.fps)).floor();
            let whole_frames = if elapsed_frames >= usize::MAX as f64 {
                usize::MAX
            } else {
                elapsed_frames as usize
            };
            if self.definition.looping {
                whole_frames % self.definition.frames
            } else {
                whole_frames.min(self.definition.frames - 1)
            }
        };
        CursorFrame {
            index: frame,
            texture_file: self.texture_file(frame),
            hot_spot: self.definition.hot_spot,
        }
    }
}

/// Case-insensitive cursor resource collection.
#[derive(Debug, Default)]
pub struct CursorCollection {
    cursors: BTreeMap<String, CursorAnimation>,
}

impl CursorCollection {
    /// Inserts a validated cursor without replacing an existing definition.
    ///
    /// # Errors
    ///
    /// Returns [`CursorError::DuplicateName`] when a cursor with the same name exists.
    pub fn insert(&mut self, cursor: CursorAnimation) -> Result<(), CursorError> {
        let key = cursor.definition.name.to_ascii_lowercase();
        if self.cursors.contains_key(&key) {
            return Err(CursorError::DuplicateName(cursor.definition.name.clone()));
        }
        self.cursors.insert(key, cursor);
        Ok(())
    }

    /// Finds a cursor definition by symbolic name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&CursorAnimation> {
        self.cursors.get(&name.to_ascii_lowercase())
    }

    /// Returns the number of registered cursor resources.
    #[must_use]
    pub fn len(&self) -> usize {
        self.cursors.len()
    }

    /// Returns true when no cursor resources are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cursors.is_empty()
    }
}
