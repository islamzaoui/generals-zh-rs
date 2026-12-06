//! TGA and DDS image decoding plus GPU texture upload.

mod bc;
mod dds;
mod format;
mod gpu;
mod tga;

pub use dds::decode_dds;
pub use format::{TextureError, TextureFormat, TextureImage, TextureMip};
pub use gpu::{GpuTexture, GpuTextureSet};
pub use tga::decode_tga;

#[cfg(test)]
mod tests;
