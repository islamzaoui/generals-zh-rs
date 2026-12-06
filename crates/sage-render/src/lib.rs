//! Cross-platform W3D renderer built on wgpu.

#![warn(missing_docs)]

mod batch;
mod mesh;
mod pipeline;
mod pose;
mod renderer;
mod terrain;
mod texture;

pub use batch::{BridgeMesh, RoadMesh, ShadowMesh, SpriteBatch, SpriteQuad, WaterMesh};
pub use mesh::{GpuMaterialBatch, GpuMesh, MAX_SKIN_BONES, RenderVertex};
pub use pipeline::{RenderLighting, RenderPassKind};
pub use pose::{PoseError, W3dAnimationRef, W3dPose, evaluate_pose};
pub use renderer::{MeshDraw, RenderScene, RendererConfig, WgpuRenderer};
pub use terrain::TerrainMesh;
pub use texture::{
    GpuTexture, GpuTextureSet, TextureError, TextureFormat, TextureImage, TextureMip, decode_dds,
    decode_tga,
};

/// Rendering errors.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// No compatible presentation adapter was found.
    #[error("no compatible GPU adapter found")]
    NoAdapter,
    /// The adapter exposed no presentation surface format.
    #[error("no compatible presentation format found")]
    NoSurfaceFormat,
    /// GPU device creation failed.
    #[error("failed to create wgpu device: {0}")]
    Device(String),
    /// An uncaptured wgpu validation/runtime error was reported by the device.
    #[error("uncaptured GPU error: {0}")]
    Uncaptured(String),
    /// Window surface creation, acquisition, or presentation failed.
    #[error("wgpu surface error: {0}")]
    Surface(String),
    /// CPU image decoding or GPU texture upload failed.
    #[error("texture error: {0}")]
    Texture(String),
    /// A W3D shader contains a blend/depth/gradient enum value not supported by the adapter mapping.
    #[error("unsupported W3D shader state: {0}")]
    InvalidShaderState(&'static str),
    /// Mesh geometry cannot be represented by the active renderer.
    #[error("invalid render mesh: {0}")]
    InvalidMesh(String),
    /// A terrain heightmap or generated geometry is invalid.
    #[error("invalid terrain data: {0}")]
    InvalidTerrain(String),
    /// A generated water, shadow, road, bridge, or sprite batch is invalid.
    #[error("invalid render batch: {0}")]
    InvalidBatch(String),
}
