//! Shared render-pipeline construction and W3D material blend-state mapping.
//!
//! Fixed-function shader, blend, and fog semantics are ported from
//! `external/generals-game-code/Core/Libraries/Source/WWVegas/WW3D2/shader.cpp`.

mod blend;
mod pass;
pub mod shader;

#[cfg(test)]
mod tests;

pub(crate) use pass::{
    MaterialBinding, MaterialUniform, VERTEX_ATTRIBUTES, create_depth_target,
    create_material_pipeline_for_pass,
};
pub use shader::{RenderLighting, RenderPassKind};
