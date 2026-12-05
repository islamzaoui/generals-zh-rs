//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/meshgeometry.cpp`, `meshmdlio.cpp`,
//! `hanim.cpp`, `hcanim.cpp`, `hmdldef.cpp`, `boxrobj.cpp`, and `part_emt.cpp`.
//! Typed metadata decoding for W3D render-object chunk families.

use crate::{W3dChunk, W3dError};

#[path = "asset-modules/types_animation.rs"]
mod animation_types;
#[path = "asset-modules/types_mesh.rs"]
mod mesh_types;
#[path = "asset-modules/types_objects.rs"]
mod object_types;

pub use animation_types::*;
pub use mesh_types::*;
pub use object_types::*;

/// A decoded top-level W3D render asset.
#[derive(Debug, Clone, PartialEq)]
pub enum W3dAsset {
    /// Mesh metadata and retained geometry chunks.
    Mesh(W3dMesh),
    /// Skeleton hierarchy and bind-pose pivots.
    Hierarchy(W3dHierarchy),
    /// Uncompressed animation metadata and retained channels.
    Animation(W3dAnimation),
    /// Compressed animation metadata and retained channels.
    CompressedAnimation(W3dCompressedAnimation),
    /// Hierarchical LOD object.
    Hlod(W3dHlod),
    /// Collision box.
    Box(W3dBox),
    /// Particle emitter.
    Emitter(W3dEmitter),
    /// Unrecognized root retained without interpretation.
    Other {
        /// Unrecognized root chunk identifier.
        chunk_type: u32,
        /// Raw size field, including the container marker bit.
        chunk_size: u32,
        /// Original child chunks retained without interpretation.
        children: Vec<W3dChunk>,
        /// Original leaf payload, retained without interpretation.
        data: Vec<u8>,
    },
}

#[path = "asset-modules/animation.rs"]
mod animation;
#[path = "asset-modules/collision.rs"]
mod collision;
#[path = "asset-modules/common.rs"]
mod common;
#[path = "asset-modules/mesh/mod.rs"]
mod mesh;
#[path = "asset-modules/objects.rs"]
mod objects;
#[cfg(test)]
use animation::{
    decode_adaptive_delta_channel, decode_classic_bit_channels, decode_compressed_bit_channels,
};
#[cfg(test)]
#[path = "asset-modules/tests/mod.rs"]
mod tests;

/// Maximum number of decoded scalar values accepted in a single animation channel.
const MAX_ANIMATION_SAMPLES: usize = 1_048_576;

/// Decodes every top-level chunk into a typed W3D render asset.
///
/// # Errors
///
/// Returns a typed-decoding error when a recognized render-object chunk is
/// structurally invalid.
pub fn decode_assets(chunks: &[W3dChunk]) -> Result<Vec<W3dAsset>, W3dError> {
    chunks.iter().map(decode_asset).collect()
}

fn decode_asset(root: &W3dChunk) -> Result<W3dAsset, W3dError> {
    match root.header.chunk_type {
        0x000 => mesh::decode_mesh(root).map(W3dAsset::Mesh),
        0x100 => animation::decode_hierarchy(root).map(W3dAsset::Hierarchy),
        0x200 => animation::decode_animation(root).map(W3dAsset::Animation),
        0x280 => animation::decode_compressed_animation(root).map(W3dAsset::CompressedAnimation),
        0x700 => objects::decode_hlod(root).map(W3dAsset::Hlod),
        0x740 => objects::decode_box(root).map(W3dAsset::Box),
        0x500 => objects::decode_emitter(root).map(W3dAsset::Emitter),
        kind => Ok(W3dAsset::Other {
            chunk_type: kind,
            chunk_size: root.header.chunk_size,
            children: root.children.clone(),
            data: root.data.clone(),
        }),
    }
}
