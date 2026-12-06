//! GPU upload and frame submission for retained WND UI overlays.

use std::sync::atomic::{AtomicBool, Ordering};

use game_client::{GameClientRenderer, GameClientUi, PreparedMeshSubmission, UiSpriteBatch};
use sage_render::{
    GpuMesh, MeshDraw, RenderLighting, RenderPassKind, RenderScene, SpriteBatch, SpriteQuad,
    W3dAnimationRef, evaluate_pose,
};
use tracing::error;
use winit::dpi::PhysicalSize;

use crate::{LoadedAnimation, LoadedModel, ui_assets::UiImageAssets, ui_fonts::UiFontAssets};

struct UploadedUiBatch {
    mesh: GpuMesh,
    texture: Option<String>,
}

fn upload_ui_meshes(
    ui: &GameClientUi,
    renderer: &GameClientRenderer,
    size: PhysicalSize<u32>,
    assets: &UiImageAssets,
    fonts: Option<&UiFontAssets>,
) -> Result<Vec<UploadedUiBatch>, sage_render::RenderError> {
    let batches = if let Some(fonts) = fonts {
        ui.build_sprite_batches_with_fonts(
            assets.images(),
            fonts.library(),
            fonts.configuration(),
            [size.width.max(1), size.height.max(1)],
        )?
    } else {
        ui.build_sprite_batches_for_viewport(
            assets.images(),
            [size.width.max(1), size.height.max(1)],
        )?
    };
    #[allow(clippy::cast_precision_loss)]
    let width = size.width.max(1) as f32;
    #[allow(clippy::cast_precision_loss)]
    let height = size.height.max(1) as f32;
    let mut uploaded = Vec::with_capacity(batches.len());
    for UiSpriteBatch { texture, batch } in batches {
        if batch.quad_count() == 0 {
            continue;
        }
        if texture
            .as_deref()
            .is_some_and(|path| assets.texture(path).is_none())
        {
            continue;
        }
        uploaded.push(UploadedUiBatch {
            mesh: batch.upload(renderer.renderer(), width, height)?,
            texture,
        });
    }
    Ok(uploaded)
}

fn mesh_draws<'a>(batches: &'a [UploadedUiBatch], assets: &'a UiImageAssets) -> Vec<MeshDraw<'a>> {
    batches
        .iter()
        .map(|batch| MeshDraw {
            mesh: &batch.mesh,
            texture: batch
                .texture
                .as_deref()
                .and_then(|path| assets.texture(path)),
            texture_set: None,
            shader: None,
            stage_count: 0,
        })
        .collect()
}

/// Renders the animated world model with the current retained WND overlay.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_model(
    ui: &GameClientUi,
    renderer: &mut GameClientRenderer,
    model: &LoadedModel,
    size: PhysicalSize<u32>,
    elapsed: f32,
    assets: &UiImageAssets,
    fonts: Option<&UiFontAssets>,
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
    let overlay_meshes = match upload_ui_meshes(ui, renderer, size, assets, fonts) {
        Ok(meshes) => meshes,
        Err(failure) => {
            error!(%failure, "Could not upload retained WND draw data");
            failed.store(true, Ordering::Release);
            return;
        }
    };
    let overlay_draws = mesh_draws(&overlay_meshes, assets);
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
    assets: &UiImageAssets,
    fonts: Option<&UiFontAssets>,
    failed: &AtomicBool,
) {
    let overlay_meshes = match upload_ui_meshes(ui, renderer, size, assets, fonts) {
        Ok(meshes) => meshes,
        Err(failure) => {
            error!(%failure, "Could not upload retained WND draw data");
            failed.store(true, Ordering::Release);
            return;
        }
    };
    let sprites = mesh_draws(&overlay_meshes, assets);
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

/// Reserved texture key for the current decoded movie frame.
pub(crate) const VIDEO_FRAME_TEXTURE_KEY: &str = "__ui/video-frame";

/// Presents a decoded movie frame as a letterboxed full-screen sprite.
pub(super) fn render_video_frame(
    renderer: &mut GameClientRenderer,
    size: PhysicalSize<u32>,
    elapsed: f32,
    frame: &sage_video::VideoFrame,
    assets: &UiImageAssets,
    failed: &AtomicBool,
) {
    let Some(texture) = assets.texture(VIDEO_FRAME_TEXTURE_KEY) else {
        return;
    };
    #[allow(clippy::cast_precision_loss)]
    let (viewport_width, viewport_height) = (size.width.max(1) as f32, size.height.max(1) as f32);
    #[allow(clippy::cast_precision_loss)]
    let (frame_width, frame_height) = (frame.width.max(1) as f32, frame.height.max(1) as f32);
    let scale = (viewport_width / frame_width).min(viewport_height / frame_height);
    let draw_width = frame_width * scale;
    let draw_height = frame_height * scale;
    let position = [
        (viewport_width - draw_width) * 0.5,
        (viewport_height - draw_height) * 0.5,
    ];

    let mut batch = SpriteBatch::default();
    if let Err(failure) = batch.push(SpriteQuad {
        position,
        size: [draw_width, draw_height],
        uv_min: [0.0, 0.0],
        uv_max: [1.0, 1.0],
        color: [1.0, 1.0, 1.0, 1.0],
    }) {
        error!(%failure, "Could not build the movie presentation quad");
        failed.store(true, Ordering::Release);
        return;
    }
    let mesh = match batch.upload(renderer.renderer(), viewport_width, viewport_height) {
        Ok(mesh) => mesh,
        Err(failure) => {
            error!(%failure, "Could not upload the movie presentation quad");
            failed.store(true, Ordering::Release);
            return;
        }
    };
    let sprites = [MeshDraw {
        mesh: &mesh,
        texture: Some(texture),
        texture_set: None,
        shader: None,
        stage_count: 0,
    }];
    if let Err(failure) = renderer.render(
        [0.0, 0.0, 0.0, 1.0],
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
        error!(%failure, "Movie frame presentation failed");
        failed.store(true, Ordering::Release);
    }
}
