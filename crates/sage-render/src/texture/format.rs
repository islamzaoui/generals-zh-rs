//! Decoded image containers and errors shared by the TGA/DDS decoders and the GPU upload path.

/// Pixel layout represented by a decoded image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureFormat {
    /// RGBA byte pixels.
    Rgba8,
    /// BC1/DXT1 blocks.
    Bc1,
    /// BC2/DXT3 blocks.
    Bc2,
    /// BC3/DXT5 blocks.
    Bc3,
}
impl TextureFormat {
    /// Returns bytes per pixel or compression block.
    #[must_use]
    pub const fn bytes_per_block(self) -> usize {
        match self {
            Self::Rgba8 => 4,
            Self::Bc1 => 8,
            Self::Bc2 | Self::Bc3 => 16,
        }
    }
    /// Returns whether this format is block-compressed.
    #[must_use]
    pub const fn is_compressed(self) -> bool {
        !matches!(self, Self::Rgba8)
    }
    pub(super) fn gpu_format(self) -> wgpu::TextureFormat {
        match self {
            Self::Rgba8 => wgpu::TextureFormat::Rgba8UnormSrgb,
            Self::Bc1 => wgpu::TextureFormat::Bc1RgbaUnormSrgb,
            Self::Bc2 => wgpu::TextureFormat::Bc2RgbaUnormSrgb,
            Self::Bc3 => wgpu::TextureFormat::Bc3RgbaUnormSrgb,
        }
    }
}
/// One decoded mip level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureMip {
    /// Mip width in texels.
    pub width: u32,
    /// Mip height in texels.
    pub height: u32,
    /// Packed pixel or compressed block bytes.
    pub data: Vec<u8>,
}
/// CPU-side image ready for GPU upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureImage {
    /// Texture storage format.
    pub format: TextureFormat,
    /// Mip levels, from largest to smallest.
    pub mips: Vec<TextureMip>,
}
impl TextureImage {
    /// Builds a single-level RGBA image.
    ///
    /// # Errors
    /// Returns an error if dimensions are zero or data length is invalid.
    pub fn rgba8(width: u32, height: u32, data: Vec<u8>) -> Result<Self, TextureError> {
        let expected = pixel_bytes(width, height, 4)?;
        if data.len() != expected {
            return Err(TextureError::InvalidDataLength {
                expected,
                actual: data.len(),
            });
        }
        Ok(Self {
            format: TextureFormat::Rgba8,
            mips: vec![TextureMip {
                width,
                height,
                data,
            }],
        })
    }
}
/// Errors raised while decoding or uploading textures.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TextureError {
    /// The image header is truncated or malformed.
    #[error("texture header is truncated or invalid")]
    InvalidHeader,
    /// Image dimensions are zero or overflow addressable memory.
    #[error("invalid texture dimensions {width}x{height}")]
    InvalidDimensions {
        /// Image width in texels.
        width: u32,
        /// Image height in texels.
        height: u32,
    },
    /// Encoded data length is incorrect.
    #[error("texture data length is {actual}, expected {expected}")]
    InvalidDataLength {
        /// Expected encoded byte length.
        expected: usize,
        /// Actual encoded byte length.
        actual: usize,
    },
    /// The image uses an unsupported TGA or DDS representation.
    #[error("unsupported texture encoding: {0}")]
    UnsupportedEncoding(String),
    /// The GPU does not support BC block compression.
    #[error("the adapter does not support BC texture compression")]
    CompressionUnavailable,
    /// The texture is not a single-level RGBA8 image.
    #[error("dynamic updates require a single-level RGBA8 texture")]
    UnsupportedDynamicUpdate,
    /// A streamed frame does not match the allocated texture dimensions.
    #[error(
        "dynamic frame is {width}x{height}, but the texture is {texture_width}x{texture_height}"
    )]
    DynamicUpdateSizeMismatch {
        /// Incoming frame width.
        width: u32,
        /// Incoming frame height.
        height: u32,
        /// Allocated texture width.
        texture_width: u32,
        /// Allocated texture height.
        texture_height: u32,
    },
}
pub(super) fn pixel_bytes(width: u32, height: u32, channels: usize) -> Result<usize, TextureError> {
    if width == 0 || height == 0 {
        return Err(TextureError::InvalidDimensions { width, height });
    }
    usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
        .and_then(|n| n.checked_mul(channels))
        .ok_or(TextureError::InvalidDimensions { width, height })
}
