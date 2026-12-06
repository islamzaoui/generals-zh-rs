//! GPU-ready vertex formats and W3D mesh buffer upload.
//!
//! Vertex-material mapper decoding is ported from
//! `external/generals-game-code/Core/Libraries/Source/WWVegas/WW3D2/vertmaterial.cpp`
//! and mapper parameter semantics from
//! `Core/Libraries/Source/WWVegas/WW3D2/mapper.cpp` at the pinned upstream revision.

mod gpu_mesh;
mod gpu_mesh_w3d;
mod gpu_mesh_w3d_batches;
mod mapper;
mod material;
mod vertex;

pub use gpu_mesh::GpuMesh;
pub use material::GpuMaterialBatch;
pub use vertex::{MAX_SKIN_BONES, RenderVertex};

#[cfg(test)]
mod tests;
