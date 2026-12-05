use crate::pipeline::RenderLighting;

use super::draw::MeshDraw;

/// Ordered world and effect queues submitted in one frame.
pub struct RenderScene<'a> {
    /// Opaque world meshes, rendered first.
    pub opaque: &'a [MeshDraw<'a>],
    /// Terrain meshes, rendered after opaque geometry.
    pub terrain: &'a [MeshDraw<'a>],
    /// Projected planar shadow geometry.
    pub shadows: &'a [MeshDraw<'a>],
    /// Alpha-blended water surfaces.
    pub water: &'a [MeshDraw<'a>],
    /// Pixel-space HUD and sprite geometry, rendered without depth testing.
    pub sprites: &'a [MeshDraw<'a>],
    /// Deterministic animation clock in seconds for texture mappers and material effects.
    pub time_seconds: f32,
    /// Scene illumination and optional fog applied to W3D vertex materials.
    pub lighting: RenderLighting,
}
