//! TGA and DDS image decoding plus GPU texture upload.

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
    fn gpu_format(self) -> wgpu::TextureFormat {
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
    InvalidDimensions { width: u32, height: u32 },
    /// Encoded data length is incorrect.
    #[error("texture data length is {actual}, expected {expected}")]
    InvalidDataLength { expected: usize, actual: usize },
    /// The image uses an unsupported TGA or DDS representation.
    #[error("unsupported texture encoding: {0}")]
    UnsupportedEncoding(String),
    /// The GPU does not support BC block compression.
    #[error("the adapter does not support BC texture compression")]
    CompressionUnavailable,
}
fn pixel_bytes(width: u32, height: u32, channels: usize) -> Result<usize, TextureError> {
    if width == 0 || height == 0 {
        return Err(TextureError::InvalidDimensions { width, height });
    }
    usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
        .and_then(|n| n.checked_mul(channels))
        .ok_or(TextureError::InvalidDimensions { width, height })
}

fn decode_tga_pixel(pixel: &[u8], grayscale: bool, depth: u8, alpha_bits: u8) -> [u8; 4] {
    match (grayscale, depth) {
        (true, 8) => [pixel[0], pixel[0], pixel[0], 255],
        (true, 16) => [pixel[0], pixel[0], pixel[0], pixel[1]],
        (false, 16) => {
            let packed = u16::from_le_bytes([pixel[0], pixel[1]]);
            let expand5 = |value: u16| ((value << 3) | (value >> 2)) as u8;
            let alpha = if alpha_bits == 0 || packed & 0x8000 != 0 {
                255
            } else {
                0
            };
            [
                expand5((packed >> 10) & 0x1f),
                expand5((packed >> 5) & 0x1f),
                expand5(packed & 0x1f),
                alpha,
            ]
        }
        (false, 24) => [pixel[2], pixel[1], pixel[0], 255],
        (false, 32) => [pixel[2], pixel[1], pixel[0], pixel[3]],
        _ => unreachable!("TGA format was validated before pixel decoding"),
    }
}

/// Decodes uncompressed and RLE-compressed 8/16-bit grayscale and 16/24/32-bit true-color TGA.
pub fn decode_tga(bytes: &[u8]) -> Result<TextureImage, TextureError> {
    if bytes.len() < 18 {
        return Err(TextureError::InvalidHeader);
    }
    let id_length = usize::from(bytes[0]);
    let color_map_type = bytes[1];
    let image_type = bytes[2];
    let width = u32::from(u16::from_le_bytes([bytes[12], bytes[13]]));
    let height = u32::from(u16::from_le_bytes([bytes[14], bytes[15]]));
    let depth = bytes[16];
    let descriptor = bytes[17];
    if color_map_type != 0 {
        return Err(TextureError::UnsupportedEncoding("TGA color maps".into()));
    }
    let (grayscale, rle) = match image_type {
        2 => (false, false),
        3 => (true, false),
        10 => (false, true),
        11 => (true, true),
        _ => {
            return Err(TextureError::UnsupportedEncoding(format!(
                "TGA image type {image_type}"
            )));
        }
    };
    let bytes_per_pixel = match (grayscale, depth) {
        (true, 8) => 1,
        (true, 16) | (false, 16) => 2,
        (false, 24) => 3,
        (false, 32) => 4,
        _ => {
            return Err(TextureError::UnsupportedEncoding(format!(
                "TGA {depth}-bit pixel encoding"
            )));
        }
    };
    let pixel_count = pixel_bytes(width, height, 1)?;
    let output_size = pixel_bytes(width, height, 4)?;
    let mut cursor = 18usize
        .checked_add(id_length)
        .ok_or(TextureError::InvalidHeader)?;
    if cursor > bytes.len() {
        return Err(TextureError::InvalidDataLength {
            expected: cursor,
            actual: bytes.len(),
        });
    }
    let alpha_bits = descriptor & 0x0f;
    let mut decoded = Vec::with_capacity(pixel_count);
    while decoded.len() < pixel_count {
        let packet_count = if rle {
            let header = *bytes.get(cursor).ok_or(TextureError::InvalidDataLength {
                expected: cursor + 1,
                actual: bytes.len(),
            })?;
            cursor += 1;
            usize::from(header & 0x7f) + 1
        } else {
            pixel_count - decoded.len()
        };
        if packet_count > pixel_count - decoded.len() {
            return Err(TextureError::InvalidHeader);
        }
        if rle && bytes[cursor - 1] & 0x80 != 0 {
            let end = cursor
                .checked_add(bytes_per_pixel)
                .ok_or(TextureError::InvalidHeader)?;
            let pixel = bytes
                .get(cursor..end)
                .ok_or(TextureError::InvalidDataLength {
                    expected: end,
                    actual: bytes.len(),
                })?;
            cursor = end;
            let rgba = decode_tga_pixel(pixel, grayscale, depth, alpha_bits);
            decoded.extend(std::iter::repeat_n(rgba, packet_count));
        } else {
            let byte_count = packet_count
                .checked_mul(bytes_per_pixel)
                .ok_or(TextureError::InvalidHeader)?;
            let end = cursor
                .checked_add(byte_count)
                .ok_or(TextureError::InvalidHeader)?;
            let packet = bytes
                .get(cursor..end)
                .ok_or(TextureError::InvalidDataLength {
                    expected: end,
                    actual: bytes.len(),
                })?;
            cursor = end;
            for pixel in packet.chunks_exact(bytes_per_pixel) {
                decoded.push(decode_tga_pixel(pixel, grayscale, depth, alpha_bits));
            }
        }
        if !rle {
            break;
        }
    }

    let mut rgba = vec![0; output_size];
    let width_usize = width as usize;
    let height_usize = height as usize;
    let right_origin = descriptor & 0x10 != 0;
    let top_origin = descriptor & 0x20 != 0;
    for (source_index, pixel) in decoded.into_iter().enumerate() {
        let sx = source_index % width_usize;
        let sy = source_index / width_usize;
        let x = if right_origin {
            width_usize - 1 - sx
        } else {
            sx
        };
        let y = if top_origin {
            sy
        } else {
            height_usize - 1 - sy
        };
        let target = (y * width_usize + x) * 4;
        rgba[target..target + 4].copy_from_slice(&pixel);
    }
    TextureImage::rgba8(width, height, rgba)
}
fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, TextureError> {
    let b = bytes
        .get(offset..offset + 4)
        .ok_or(TextureError::InvalidHeader)?;
    Ok(u32::from_le_bytes(b.try_into().expect("four bytes")))
}
fn mask_channel(pixel: u32, mask: u32, default: u8) -> u8 {
    if mask == 0 {
        return default;
    }
    let shift = mask.trailing_zeros();
    let max = mask >> shift;
    let value = (pixel & mask) >> shift;
    ((u64::from(value) * 255 + u64::from(max) / 2) / u64::from(max)) as u8
}
/// Decodes DDS DXT1/DXT3/DXT5 and uncompressed 32-bit RGBA/BGRA images.
///
/// BC blocks and mip levels are retained without lossy CPU decompression.
pub fn decode_dds(bytes: &[u8]) -> Result<TextureImage, TextureError> {
    if bytes.len() < 128 || &bytes[..4] != b"DDS " || u32_at(bytes, 4)? != 124 {
        return Err(TextureError::InvalidHeader);
    }
    let width = u32_at(bytes, 16)?;
    let height = u32_at(bytes, 12)?;
    let header_flags = u32_at(bytes, 8)?;
    let declared_pitch = u32_at(bytes, 20)? as usize;
    let mip_count = u32_at(bytes, 28)?.max(1);
    let flags = u32_at(bytes, 80)?;
    let fourcc = bytes.get(84..88).ok_or(TextureError::InvalidHeader)?;
    let bit_count = u32_at(bytes, 88)?;
    let masks = [
        u32_at(bytes, 92)?,
        u32_at(bytes, 96)?,
        u32_at(bytes, 100)?,
        u32_at(bytes, 104)?,
    ];
    let format = if flags & 4 != 0 {
        match fourcc {
            b"DXT1" => TextureFormat::Bc1,
            b"DXT3" => TextureFormat::Bc2,
            b"DXT5" => TextureFormat::Bc3,
            b"DX10" => {
                return Err(TextureError::UnsupportedEncoding(
                    "DDS DX10 extension".into(),
                ));
            }
            _ => return Err(TextureError::UnsupportedEncoding("DDS FOURCC".into())),
        }
    } else if flags & 0x40 != 0 && bit_count == 32 {
        TextureFormat::Rgba8
    } else {
        return Err(TextureError::UnsupportedEncoding("DDS pixel format".into()));
    };
    pixel_bytes(width, height, 1)?;
    let maximum_mip_count = u32::BITS - width.max(height).leading_zeros();
    if mip_count > maximum_mip_count {
        return Err(TextureError::InvalidHeader);
    }
    let mut mips = Vec::new();
    let mut offset = 128usize;
    let mut mw = width;
    let mut mh = height;
    for level in 0..mip_count {
        let packed_row_bytes = if format.is_compressed() {
            (mw as usize)
                .div_ceil(4)
                .checked_mul(format.bytes_per_block())
        } else {
            Some(
                (mw as usize)
                    .checked_mul(4)
                    .ok_or(TextureError::InvalidHeader)?,
            )
        }
        .ok_or(TextureError::InvalidHeader)?;
        let source_row_pitch =
            if format == TextureFormat::Rgba8 && level == 0 && header_flags & 0x8 != 0 {
                declared_pitch.max(packed_row_bytes)
            } else {
                packed_row_bytes
            };
        let row_count = if format.is_compressed() {
            (mh as usize).div_ceil(4)
        } else {
            mh as usize
        };
        let len = source_row_pitch
            .checked_mul(row_count)
            .ok_or(TextureError::InvalidHeader)?;
        let end = offset.checked_add(len).ok_or(TextureError::InvalidHeader)?;
        let src = bytes
            .get(offset..end)
            .ok_or(TextureError::InvalidDataLength {
                expected: end,
                actual: bytes.len(),
            })?;
        let data = if format == TextureFormat::Rgba8 {
            let mut rgba = Vec::with_capacity(pixel_bytes(mw, mh, 4)?);
            for row in src.chunks_exact(source_row_pitch).take(row_count) {
                for p in row[..packed_row_bytes].chunks_exact(4) {
                    let px = u32::from_le_bytes(p.try_into().expect("four bytes"));
                    rgba.extend_from_slice(&[
                        mask_channel(px, masks[0], 0),
                        mask_channel(px, masks[1], 0),
                        mask_channel(px, masks[2], 0),
                        mask_channel(px, masks[3], 255),
                    ]);
                }
            }
            rgba
        } else {
            src.to_vec()
        };
        mips.push(TextureMip {
            width: mw,
            height: mh,
            data,
        });
        offset = end;
        mw = (mw / 2).max(1);
        mh = (mh / 2).max(1);
    }
    Ok(TextureImage { format, mips })
}

const W3D_TEXTURE_NO_LOD: u16 = 0x0004;
const W3D_TEXTURE_CLAMP_U: u16 = 0x0008;
const W3D_TEXTURE_CLAMP_V: u16 = 0x0010;
const W3D_TEXTURE_MIP_LEVELS_MASK: u16 = 0x00c0;
const W3D_TEXTURE_TYPE_MASK: u16 = 0x1000;
const W3D_TEXTURE_TYPE_BUMPMAP: u16 = 0x1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct TextureSamplerOptions {
    clamp_u: bool,
    clamp_v: bool,
    max_mip_levels: Option<usize>,
}

fn w3d_texture_sampler_options(attributes: Option<u16>) -> TextureSamplerOptions {
    let attributes = attributes.unwrap_or(0);
    let no_lod = attributes & W3D_TEXTURE_NO_LOD != 0;
    let bump_map = attributes & W3D_TEXTURE_TYPE_MASK == W3D_TEXTURE_TYPE_BUMPMAP;
    let max_mip_levels = if no_lod || bump_map {
        Some(1)
    } else {
        match attributes & W3D_TEXTURE_MIP_LEVELS_MASK {
            0x0040 => Some(2),
            0x0080 => Some(3),
            0x00c0 => Some(4),
            _ => None,
        }
    };
    TextureSamplerOptions {
        clamp_u: attributes & W3D_TEXTURE_CLAMP_U != 0,
        clamp_v: attributes & W3D_TEXTURE_CLAMP_V != 0,
        max_mip_levels,
    }
}

/// A texture uploaded to the GPU with a filtering sampler.
pub struct GpuTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    bind_group: wgpu::BindGroup,
}
impl GpuTexture {
    /// Uploads a decoded image.
    ///
    /// # Errors
    /// Returns an error for malformed mip data or missing BC support.
    pub fn upload(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        image: &TextureImage,
    ) -> Result<Self, TextureError> {
        Self::upload_with_sampler_options(
            device,
            queue,
            layout,
            image,
            TextureSamplerOptions::default(),
        )
    }

    pub(crate) fn upload_with_w3d_attributes(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        image: &TextureImage,
        attributes: Option<u16>,
    ) -> Result<Self, TextureError> {
        Self::upload_with_sampler_options(
            device,
            queue,
            layout,
            image,
            w3d_texture_sampler_options(attributes),
        )
    }

    fn upload_with_sampler_options(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        image: &TextureImage,
        sampler_options: TextureSamplerOptions,
    ) -> Result<Self, TextureError> {
        let base = image.mips.first().ok_or(TextureError::InvalidHeader)?;
        if image.format.is_compressed()
            && !device
                .features()
                .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
        {
            return Err(TextureError::CompressionUnavailable);
        }
        let mut width = base.width;
        let mut height = base.height;
        for mip in &image.mips {
            if mip.width != width || mip.height != height {
                return Err(TextureError::InvalidHeader);
            }
            let expected = if image.format.is_compressed() {
                (width as usize)
                    .div_ceil(4)
                    .checked_mul((height as usize).div_ceil(4))
                    .and_then(|n| n.checked_mul(image.format.bytes_per_block()))
            } else {
                pixel_bytes(width, height, 4).ok()
            }
            .ok_or(TextureError::InvalidHeader)?;
            if mip.data.len() != expected {
                return Err(TextureError::InvalidDataLength {
                    expected,
                    actual: mip.data.len(),
                });
            }
            width = (width / 2).max(1);
            height = (height / 2).max(1);
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sage-render-texture"),
            size: wgpu::Extent3d {
                width: base.width,
                height: base.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: image.mips.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: image.format.gpu_format(),
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, mip) in image.mips.iter().enumerate() {
            let row_bytes = if image.format.is_compressed() {
                (mip.width as usize).div_ceil(4) * image.format.bytes_per_block()
            } else {
                mip.width as usize * 4
            };
            queue.write_texture(
                wgpu::ImageCopyTexture {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &mip.data,
                wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: mip.width,
                    height: mip.height,
                    depth_or_array_layers: 1,
                },
            );
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let available_mip_levels = image.mips.len();
        let maximum_mip_levels = sampler_options
            .max_mip_levels
            .unwrap_or(available_mip_levels)
            .min(available_mip_levels)
            .max(1);
        let maximum_lod = (maximum_mip_levels - 1) as f32;
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sage-render-texture-sampler"),
            address_mode_u: if sampler_options.clamp_u {
                wgpu::AddressMode::ClampToEdge
            } else {
                wgpu::AddressMode::Repeat
            },
            address_mode_v: if sampler_options.clamp_v {
                wgpu::AddressMode::ClampToEdge
            } else {
                wgpu::AddressMode::Repeat
            },
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: if maximum_mip_levels == 1 {
                wgpu::FilterMode::Nearest
            } else {
                wgpu::FilterMode::Linear
            },
            lod_min_clamp: 0.0,
            lod_max_clamp: maximum_lod,
            ..Default::default()
        });
        // A single-texture binding duplicates the same image into all four
        // splat channels so it remains a valid fallback for ordinary meshes.
        let entries = [
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ];
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sage-render-texture-bind-group"),
            layout,
            entries: &entries,
        });
        Ok(Self {
            texture,
            view,
            sampler,
            bind_group,
        })
    }
    /// Returns the underlying wgpu texture.
    #[must_use]
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
    /// Returns the texture view.
    #[must_use]
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }
    pub(crate) fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }
}

/// A four-layer GPU texture binding used by terrain splat rendering.
pub struct GpuTextureSet {
    bind_group: wgpu::BindGroup,
}

impl GpuTextureSet {
    /// Builds a four-texture binding from already-uploaded images.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        layers: [&GpuTexture; 4],
    ) -> Self {
        let entries = [
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&layers[0].view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&layers[0].sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&layers[1].view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(&layers[1].sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(&layers[2].view),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::Sampler(&layers[2].sampler),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::TextureView(&layers[3].view),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: wgpu::BindingResource::Sampler(&layers[3].sampler),
            },
        ];
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sage-render-terrain-splat-bind-group"),
            layout,
            entries: &entries,
        });
        Self { bind_group }
    }

    pub(crate) fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn w3d_texture_attributes_select_clamp_axes_and_mip_levels() {
        assert_eq!(
            w3d_texture_sampler_options(None),
            TextureSamplerOptions::default()
        );
        assert_eq!(
            w3d_texture_sampler_options(Some(0x0008)),
            TextureSamplerOptions {
                clamp_u: true,
                clamp_v: false,
                max_mip_levels: None,
            }
        );
        assert_eq!(
            w3d_texture_sampler_options(Some(0x0010)),
            TextureSamplerOptions {
                clamp_u: false,
                clamp_v: true,
                max_mip_levels: None,
            }
        );
        assert_eq!(
            w3d_texture_sampler_options(Some(0x0018 | 0x0040)),
            TextureSamplerOptions {
                clamp_u: true,
                clamp_v: true,
                max_mip_levels: Some(2),
            }
        );
        assert_eq!(
            w3d_texture_sampler_options(Some(0x0080)).max_mip_levels,
            Some(3)
        );
        assert_eq!(
            w3d_texture_sampler_options(Some(0x00c0)).max_mip_levels,
            Some(4)
        );
        assert_eq!(
            w3d_texture_sampler_options(Some(0x0004)).max_mip_levels,
            Some(1)
        );
        assert_eq!(
            w3d_texture_sampler_options(Some(0x1000)).max_mip_levels,
            Some(1)
        );
    }

    #[test]
    fn tga_decodes_bottom_left_bgr_pixels_to_top_left_rgba() {
        let mut tga = vec![0; 18];
        tga[2] = 2;
        tga[12..14].copy_from_slice(&1_u16.to_le_bytes());
        tga[14..16].copy_from_slice(&2_u16.to_le_bytes());
        tga[16] = 24;
        tga.extend_from_slice(&[255, 0, 0, 0, 0, 255]);
        let image = decode_tga(&tga).unwrap();
        assert_eq!(image.mips[0].data, [255, 0, 0, 255, 0, 0, 255, 255]);
    }
    #[test]
    fn tga_rle_grayscale_preserves_opaque_alpha_and_origin() {
        let mut tga = vec![0; 18];
        tga[2] = 11;
        tga[12..14].copy_from_slice(&2_u16.to_le_bytes());
        tga[14..16].copy_from_slice(&1_u16.to_le_bytes());
        tga[16] = 8;
        tga[17] = 0x20;
        tga.extend_from_slice(&[0x81, 64]);
        let image = decode_tga(&tga).unwrap();
        assert_eq!(image.mips[0].data, [64, 64, 64, 255, 64, 64, 64, 255]);
    }

    #[test]
    fn tga_truecolor_16_decodes_5551_alpha() {
        let mut tga = vec![0; 18];
        tga[2] = 2;
        tga[12..14].copy_from_slice(&1_u16.to_le_bytes());
        tga[14..16].copy_from_slice(&1_u16.to_le_bytes());
        tga[16] = 16;
        tga[17] = 1;
        tga.extend_from_slice(&0xfc00_u16.to_le_bytes());
        let image = decode_tga(&tga).unwrap();
        assert_eq!(image.mips[0].data, [255, 0, 0, 255]);
    }

    #[test]
    fn dds_rejects_mip_levels_beyond_the_complete_chain() {
        let mut dds = vec![0; 144];
        dds[..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124_u32.to_le_bytes());
        dds[12..16].copy_from_slice(&1_u32.to_le_bytes());
        dds[16..20].copy_from_slice(&1_u32.to_le_bytes());
        dds[28..32].copy_from_slice(&2_u32.to_le_bytes());
        dds[80..84].copy_from_slice(&4_u32.to_le_bytes());
        dds[84..88].copy_from_slice(b"DXT1");

        assert_eq!(decode_dds(&dds), Err(TextureError::InvalidHeader));
    }

    #[test]
    fn dds_retains_bc1_mips_without_decompression() {
        let mut dds = vec![0; 144];
        dds[..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124_u32.to_le_bytes());
        dds[12..16].copy_from_slice(&4_u32.to_le_bytes());
        dds[16..20].copy_from_slice(&4_u32.to_le_bytes());
        dds[28..32].copy_from_slice(&2_u32.to_le_bytes());
        dds[80..84].copy_from_slice(&4_u32.to_le_bytes());
        dds[84..88].copy_from_slice(b"DXT1");
        let image = decode_dds(&dds).unwrap();
        assert_eq!(image.format, TextureFormat::Bc1);
        assert_eq!(image.mips.len(), 2);
        assert_eq!(image.mips[0].data.len(), 8);
    }
}
