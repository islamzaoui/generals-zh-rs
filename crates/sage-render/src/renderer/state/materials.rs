use std::collections::HashMap;

use crate::{
    RenderError,
    mesh::{GpuMaterialBatch, GpuMesh},
    pipeline::{RenderLighting, RenderPassKind},
    renderer::{MeshDraw, RenderScene},
    texture::{GpuTexture, GpuTextureSet},
};

use super::WgpuRenderer;

impl WgpuRenderer {
    /// Uploads all W3D geometry and material bindings for the selected pass.
    ///
    /// # Errors
    /// Returns an error when the requested pass is missing or references invalid
    /// geometry, texture coordinates, shader state, or skinning data.
    pub fn upload_mesh_material_pass_batches(
        &self,
        mesh: &sage_w3d::W3dMesh,
        pass_index: usize,
    ) -> Result<Vec<GpuMaterialBatch>, RenderError> {
        GpuMesh::from_w3d_full_material_pass_batches(
            &self.device,
            mesh,
            pass_index,
            &self.transform_layout,
            &self.bone_layout,
        )
    }

    /// Draws W3D material batches in the opaque world pass.
    ///
    /// # Errors
    /// Returns an error if the surface or material state cannot be rendered.
    pub fn render_material_batches(
        &mut self,
        clear: [f64; 4],
        batches: &[GpuMaterialBatch],
        texture_cache: &HashMap<String, GpuTexture>,
    ) -> Result<(), RenderError> {
        self.render_material_batches_in_pass(
            clear,
            batches,
            texture_cache,
            RenderPassKind::Opaque,
            0.0,
        )
    }

    /// Draws W3D material batches in the selected specialized scene pass.
    ///
    /// Each W3D texture stage resolves independently from the uploaded texture cache;
    /// absent names use the white fallback texture. The frame clock drives animated
    /// W3D texture mappers.
    ///
    /// # Errors
    /// Returns an error for invalid time, unsupported shader state, or surface failure.
    pub fn render_material_batches_in_pass(
        &mut self,
        clear: [f64; 4],
        batches: &[GpuMaterialBatch],
        texture_cache: &HashMap<String, GpuTexture>,
        pass_kind: RenderPassKind,
        time_seconds: f32,
    ) -> Result<(), RenderError> {
        self.render_material_batches_in_pass_with_lighting(
            clear,
            batches,
            texture_cache,
            pass_kind,
            time_seconds,
            RenderLighting::default(),
        )
    }

    /// Draws a W3D material pass with caller-supplied scene lighting and fog.
    ///
    /// # Errors
    /// Returns an error for invalid lighting, frame time, shader state, or surface failure.
    pub fn render_material_batches_in_pass_with_lighting(
        &mut self,
        clear: [f64; 4],
        batches: &[GpuMaterialBatch],
        texture_cache: &HashMap<String, GpuTexture>,
        pass_kind: RenderPassKind,
        time_seconds: f32,
        lighting: RenderLighting,
    ) -> Result<(), RenderError> {
        let texture_sets: Vec<GpuTextureSet> = batches
            .iter()
            .map(|batch| {
                let layers: [&GpuTexture; 4] = std::array::from_fn(|stage_index| {
                    batch
                        .texture_stage_names
                        .get(stage_index)
                        .and_then(Option::as_ref)
                        .and_then(|name| texture_cache.get(name))
                        .unwrap_or(&self.white_texture)
                });
                self.create_texture_set(layers)
            })
            .collect();
        let draws: Vec<MeshDraw<'_>> = batches
            .iter()
            .zip(&texture_sets)
            .map(|(batch, texture_set)| MeshDraw {
                mesh: &batch.mesh,
                texture: None,
                texture_set: Some(texture_set),
                shader: batch.shader,
                stage_count: batch.stage_count,
            })
            .collect();
        let empty: [MeshDraw<'_>; 0] = [];
        let scene = pass_scene(pass_kind, &draws, &empty, time_seconds, lighting);
        self.render_scene(clear, &scene)
    }
}

/// Builds the single-queue scene for one specialized pass.
///
/// Caller lighting is passed through for every pass kind; no branch may
/// silently substitute `RenderLighting::default()`.
fn pass_scene<'a>(
    pass_kind: RenderPassKind,
    draws: &'a [MeshDraw<'a>],
    empty: &'a [MeshDraw<'a>],
    time_seconds: f32,
    lighting: RenderLighting,
) -> RenderScene<'a> {
    let mut scene = RenderScene {
        opaque: empty,
        terrain: empty,
        shadows: empty,
        water: empty,
        sprites: empty,
        time_seconds,
        lighting,
    };
    match pass_kind {
        RenderPassKind::Opaque => scene.opaque = draws,
        RenderPassKind::Terrain => scene.terrain = draws,
        RenderPassKind::Shadow => scene.shadows = draws,
        RenderPassKind::Water => scene.water = draws,
        RenderPassKind::Sprite => scene.sprites = draws,
    }
    scene
}

#[cfg(test)]
mod lighting_pass_through_tests {
    use super::*;

    #[test]
    fn caller_lighting_reaches_every_pass_kind() {
        let lighting = RenderLighting {
            directional_color: [0.25, 0.5, 0.75],
            fog_enabled: true,
            fog_start: 10.0,
            fog_end: 100.0,
            ..Default::default()
        };
        let empty: [MeshDraw<'_>; 0] = [];
        for kind in [
            RenderPassKind::Opaque,
            RenderPassKind::Terrain,
            RenderPassKind::Shadow,
            RenderPassKind::Water,
            RenderPassKind::Sprite,
        ] {
            let scene = pass_scene(kind, &empty, &empty, 1.5, lighting);
            assert_eq!(scene.lighting, lighting, "{kind:?} dropped caller lighting");
            assert_eq!(scene.time_seconds, 1.5);
        }
    }
}
