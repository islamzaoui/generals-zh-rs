//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/meshgeometry.cpp`, `meshmdlio.cpp`,
//! `hanim.cpp`, `hcanim.cpp`, `hmdldef.cpp`, `boxrobj.cpp`, and `part_emt.cpp`.
//! Typed metadata decoding for W3D render-object chunk families.

use crate::{W3dChunk, W3dError};

mod animation_types;
mod mesh_types;
mod object_types;
mod sphere_ring_types;

pub use animation_types::*;
pub use mesh_types::*;
pub use object_types::*;
pub use sphere_ring_types::*;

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
    /// Morph animation (pose transitions).
    MorphAnimation(W3dMorphAnimation),
    /// Hierarchical LOD object.
    Hlod(W3dHlod),
    /// Collision box.
    Box(W3dBox),
    /// Particle emitter.
    Emitter(W3dEmitter),
    /// Aggregate (hierarchy model plus bone-attached sub-objects).
    Aggregate(W3dAggregate),
    /// Collection of render-object names.
    Collection(W3dCollection),
    /// Snap-points array (`snappts.cpp` `SnapPointsClass`).
    Points(Vec<[f32; 3]>),
    /// Null object.
    NullObject(W3dNullObject),
    /// Dazzle (glare) object.
    Dazzle(W3dDazzle),
    /// Hierarchy model.
    HModel(W3dHModel),
    /// LOD model.
    LodModel(W3dLodModel),
    /// Procedural sphere.
    Sphere(W3dSphere),
    /// Procedural ring.
    Ring(W3dRing),
    /// Unrecognized root retained without interpretation. This is also
    /// where permanently-raw families land: DEFORM (`0x58`-`0x5b`),
    /// `PS2_SHADERS` (`0x80`), LIGHT (`0x460`), LIGHTSCAPE (`0x800`),
    /// SOUNDROBJ (`0xa00`), and SHDMESH (`0xb00`-`0xb4d`).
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

mod animation;
mod collision;
mod common;
mod emitter;
mod mesh;
mod objects;
mod sphere_ring;
#[cfg(test)]
use animation::{
    adaptive_filter, decode_adaptive_delta_channel, decode_classic_bit_channels,
    decode_compressed_bit_channels,
};
#[cfg(test)]
mod tests;

/// Maximum number of decoded scalar values accepted in a single animation channel.
const MAX_ANIMATION_SAMPLES: usize = 1_048_576;

/// Decodes every top-level chunk into a typed W3D render asset.
///
/// Failure isolation mirrors the upstream asset manager, which loads each
/// top-level chunk with its own loader and keeps going when one fails: a
/// recognized asset whose typed decoding fails is retained verbatim as
/// [`W3dAsset::Other`] instead of aborting the whole file. Structural
/// chunk-parse failures are not affected; those are reported by
/// `parse_chunks`/`parse_assets` before decoding starts.
///
/// # Errors
///
/// Never fails for per-asset decode errors (see above); the `Result` is
/// retained for API compatibility.
pub fn decode_assets(chunks: &[W3dChunk]) -> Result<Vec<W3dAsset>, W3dError> {
    Ok(chunks
        .iter()
        .map(|root| decode_asset(root).unwrap_or_else(|_| other_asset(root)))
        .collect())
}

fn other_asset(root: &W3dChunk) -> W3dAsset {
    W3dAsset::Other {
        chunk_type: root.header.chunk_type,
        chunk_size: root.header.chunk_size,
        children: root.children.clone(),
        data: root.data.clone(),
    }
}

fn decode_asset(root: &W3dChunk) -> Result<W3dAsset, W3dError> {
    match root.header.chunk_type {
        0x000 => mesh::decode_mesh(root).map(W3dAsset::Mesh),
        0x100 => animation::decode_hierarchy(root).map(W3dAsset::Hierarchy),
        0x200 => animation::decode_animation(root).map(W3dAsset::Animation),
        0x280 => animation::decode_compressed_animation(root).map(W3dAsset::CompressedAnimation),
        0x2c0 => animation::decode_morph_animation(root).map(W3dAsset::MorphAnimation),
        0x700 => objects::decode_hlod(root).map(W3dAsset::Hlod),
        0x740 => objects::decode_box(root).map(W3dAsset::Box),
        0x500 => emitter::decode_emitter(root).map(W3dAsset::Emitter),
        0x600 => objects::decode_aggregate(root).map(W3dAsset::Aggregate),
        0x420 => objects::decode_collection(root).map(W3dAsset::Collection),
        0x440 => Ok(W3dAsset::Points(objects::decode_points(root))),
        0x750 => objects::decode_null_object(root).map(W3dAsset::NullObject),
        0x900 => Ok(W3dAsset::Dazzle(objects::decode_dazzle(root))),
        0x300 => objects::decode_hmodel(root).map(W3dAsset::HModel),
        0x400 => objects::decode_lod_model(root).map(W3dAsset::LodModel),
        0x741 => sphere_ring::decode_sphere(root).map(W3dAsset::Sphere),
        0x742 => sphere_ring::decode_ring(root).map(W3dAsset::Ring),
        _ => Ok(other_asset(root)),
    }
}
