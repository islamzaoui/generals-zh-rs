use crate::{
    RenderError,
    texture::{GpuTexture, GpuTextureSet, TextureImage},
};

use super::WgpuRenderer;

impl WgpuRenderer {
    /// Creates a GPU texture from decoded TGA or DDS data.
    ///
    /// # Errors
    /// Returns an error when texture data or GPU format support is invalid.
    pub fn upload_texture(&self, image: &TextureImage) -> Result<GpuTexture, RenderError> {
        GpuTexture::upload(&self.device, &self.queue, &self.texture_layout, image)
            .map_err(|error| RenderError::Texture(error.to_string()))
    }

    /// Uploads a W3D texture and applies its serialized address/mipmap attributes.
    ///
    /// # Errors
    /// Returns an error for malformed mip data or unavailable GPU format support.
    pub fn upload_w3d_texture(
        &self,
        image: &TextureImage,
        attributes: Option<u16>,
    ) -> Result<GpuTexture, RenderError> {
        GpuTexture::upload_with_w3d_attributes(
            &self.device,
            &self.queue,
            &self.texture_layout,
            image,
            attributes,
        )
        .map_err(|error| RenderError::Texture(error.to_string()))
    }

    /// Creates a bind group that maps four uploaded textures to the terrain splat channels.
    ///
    /// # Errors
    /// Returns an error only if wgpu validation rejects the bind group.
    pub fn create_texture_set(&self, layers: [&GpuTexture; 4]) -> GpuTextureSet {
        GpuTextureSet::new(&self.device, &self.texture_layout, layers)
    }

    /// Returns the renderer-owned opaque white fallback texture.
    #[must_use]
    pub fn white_texture(&self) -> &GpuTexture {
        &self.white_texture
    }

    /// Returns the renderer-owned magenta/black checker fallback texture,
    /// used for referenced textures that cannot be resolved or decoded.
    #[must_use]
    pub fn checker_texture(&self) -> &GpuTexture {
        &self.checker_texture
    }
}
