//! GPU upload and frame submission for retained WND UI overlays.

use std::sync::atomic::{AtomicBool, Ordering};

use game_client::{GameClientRenderer, GameClientUi, PreparedMeshSubmission};
use sage_render::{
    GpuMesh, MeshDraw, RenderLighting, RenderPassKind, RenderScene, W3dAnimationRef,
    evaluate_pose,
};
use tracing::error;
use winit::dpi::PhysicalSize;

use crate::{LoadedAnimation, LoadedModel};

fn upload_ui_mesh(
    ui: &GameClientUi,
    renderer: &GameClientRenderer,
    size: PhysicalSize<u32>,
) -> Result<Option<GpuMesh>, sage_render::RenderError> {
    let batch = ui.build_sprite_batch()?;
    if batch.quad_count() == 0 {
        return Ok(None);
    }
    #[allow(clippy::cast_precision_loss)]
    let width = size.width.max(1) as f32;
    #[allow(clippy::cast_precision_loss)]
    let height = size.height.max(1) as f32;
    batch.upload(renderer.renderer(), width, height).map(Some)
}

/// Renders the animated world model with the current retained WND overlay.
pub(super) fn render_model(
    ui: &GameClientUi,
    renderer: &mut GameClientRenderer,
    model: &LoadedModel,
    size: PhysicalSize<u32>,
    elapsed: f32,
    failed: &AtomicBool,
) {
    if let Some(hierarchy) = model.hierarchy.as_ref() {
        let animation = model.animation.as_ref().map(|animation| match animation {
            LoadedAnimation::Classic(animation) => W3dAnimationRef::Classic(animation),
            LoadedAnimation::Compressed(animation) => W3dAnimationRef::Compressed(animation),
        });
        match evaluate_pose(hierarchy, animation, elapsed) {
            Ok(pose) => {
                if let Err(failure) = model.mesh.apply_pose(renderer.renderer(), &pose) {
                    error!(%failure, "Could not upload the current W3D hierarchy pose");
                    failed.store(true, Ordering::Release);
                    return;
                }
            }
            Err(failure) => {
                error!(%failure, "Could not evaluate the current W3D hierarchy pose");
                failed.store(true, Ordering::Release);
                return;
            }
        }
    }
    let overlay_mesh = match upload_ui_mesh(ui, renderer, size) {
        Ok(mesh) => mesh,
        Err(failure) => {
            error!(%failure, "Could not upload retained WND draw data");
            failed.store(true, Ordering::Release);
            return;
        }
    };
    let overlay_draws: Vec<_> = overlay_mesh
        .as_ref()
        .map(|mesh| MeshDraw {
            mesh,
            texture: None,
            texture_set: None,
            shader: None,
            stage_count: 0,
        })
        .into_iter()
        .collect();
    let lighting = RenderLighting {
        direction_to_light: [0.35, -0.45, 0.82],
        directional_color: [0.85, 0.82, 0.76],
        ambient_color: [0.32, 0.34, 0.38],
        fog_color: [0.12, 0.16, 0.21, 1.0],
        fog_start: model.radius * 4.0,
        fog_end: model.radius * 30.0,
        fog_enabled: false,
    };
    if let Err(failure) = renderer.render_prepared_scene_with_overlay(
        [0.025, 0.035, 0.055, 1.0],
        &[PreparedMeshSubmission {
            mesh: &model.mesh,
            pass: RenderPassKind::Opaque,
        }],
        elapsed,
        lighting,
        &overlay_draws,
    ) {
        error!(%failure, "Game-client W3D frame submission failed");
        failed.store(true, Ordering::Release);
    }
}

/// Renders the retained WND overlay when no world model is available.
pub(super) fn render_empty_scene(
    ui: &GameClientUi,
    renderer: &mut GameClientRenderer,
    size: PhysicalSize<u32>,
    elapsed: f32,
    failed: &AtomicBool,
) {
    let overlay_mesh = match upload_ui_mesh(ui, renderer, size) {
        Ok(mesh) => mesh,
        Err(failure) => {
            error!(%failure, "Could not upload retained WND draw data");
            failed.store(true, Ordering::Release);
            return;
        }
    };
    let sprites: Vec<_> = overlay_mesh
        .as_ref()
        .map(|mesh| MeshDraw {
            mesh,
            texture: None,
            texture_set: None,
            shader: None,
            stage_count: 0,
        })
        .into_iter()
        .collect();
    if let Err(failure) = renderer.render(
        [0.025, 0.035, 0.055, 1.0],
        &RenderScene {
            opaque: &[],
            terrain: &[],
            shadows: &[],
            water: &[],
            sprites: &sprites,
            time_seconds: elapsed,
            lighting: RenderLighting::default(),
        },
    ) {
        error!(%failure, "Empty game-client frame submission failed");
        failed.store(true, Ordering::Release);
    }
}
