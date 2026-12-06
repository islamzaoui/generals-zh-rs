//! GPU texture upload, sampling, and bind-group construction.

#![allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]

use super::format::{TextureError, TextureImage, pixel_bytes};

const W3D_TEXTURE_NO_LOD: u16 = 0x0004;
const W3D_TEXTURE_CLAMP_U: u16 = 0x0008;
const W3D_TEXTURE_CLAMP_V: u16 = 0x0010;
const W3D_TEXTURE_MIP_LEVELS_MASK: u16 = 0x00c0;
const W3D_TEXTURE_TYPE_MASK: u16 = 0x1000;
const W3D_TEXTURE_TYPE_BUMPMAP: u16 = 0x1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct TextureSamplerOptions {
    pub(super) clamp_u: bool,
    pub(super) clamp_v: bool,
    pub(super) max_mip_levels: Option<usize>,
}

pub(super) fn w3d_texture_sampler_options(attributes: Option<u16>) -> TextureSamplerOptions {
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

    #[allow(clippy::too_many_lines)]
    fn upload_with_sampler_options(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        image: &TextureImage,
        sampler_options: TextureSamplerOptions,
    ) -> Result<Self, TextureError> {
        // Without TEXTURE_COMPRESSION_BC, decompress every mip on the CPU
        // (texture/bc.rs) and upload RGBA8 instead of failing the mesh.
        let decompressed;
        let image = if image.format.is_compressed()
            && !device
                .features()
                .contains(wgpu::Features::TEXTURE_COMPRESSION_BC)
        {
            let mut mips = Vec::with_capacity(image.mips.len());
            for mip in &image.mips {
                mips.push(super::format::TextureMip {
                    width: mip.width,
                    height: mip.height,
                    data: super::bc::decompress_bc_mip(
                        image.format,
                        mip.width,
                        mip.height,
                        &mip.data,
                        false,
                    )?,
                });
            }
            decompressed = TextureImage {
                format: super::format::TextureFormat::Rgba8,
                mips,
            };
            &decompressed
        } else {
            image
        };
        let base = image.mips.first().ok_or(TextureError::InvalidHeader)?;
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
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &mip.data,
                wgpu::TexelCopyBufferLayout {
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
    /// Replaces the pixels of an existing single-level RGBA8 texture.
    ///
    /// The texture allocation and bind group remain stable, so frame streaming does not
    /// allocate a new GPU texture for every decoded image.
    ///
    /// # Errors
    ///
    /// Returns an error when the texture format, dimensions, or pixel byte count do not match.
    pub fn update_rgba8(
        &self,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<(), TextureError> {
        if self.texture.format() != wgpu::TextureFormat::Rgba8UnormSrgb
            || self.texture.mip_level_count() != 1
        {
            return Err(TextureError::UnsupportedDynamicUpdate);
        }
        let size = self.texture.size();
        if width != size.width || height != size.height {
            return Err(TextureError::DynamicUpdateSizeMismatch {
                width,
                height,
                texture_width: size.width,
                texture_height: size.height,
            });
        }
        let expected = pixel_bytes(width, height, 4)?;
        if pixels.len() != expected {
            return Err(TextureError::InvalidDataLength {
                expected,
                actual: pixels.len(),
            });
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        Ok(())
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
