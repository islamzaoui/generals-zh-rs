//! Westwood 3D (`.w3d`) binary chunk format parser: meshes, hierarchies, animations, HLODs.

#![warn(missing_docs)]

/// W3D chunk parsing errors.
#[derive(Debug, thiserror::Error)]
pub enum W3dError {
    /// Underlying I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Top-level W3D chunk header (`W3dChunkHeader`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct W3dChunkHeader {
    /// Chunk type identifier.
    pub chunk_type: u32,
    /// Payload size in bytes (MSB indicates sub-chunks).
    pub chunk_size: u32,
}
