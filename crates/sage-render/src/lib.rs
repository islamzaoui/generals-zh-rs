//! `wgpu`-based renderer replacing DirectX 8 / `WW3D2`.

#![warn(missing_docs)]

/// Rendering errors.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// Failed to acquire a compatible GPU adapter.
    #[error("no compatible GPU adapter found")]
    NoAdapter,
}
