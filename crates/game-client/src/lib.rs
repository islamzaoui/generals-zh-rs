//! `GeneralsMD` client presentation: `Drawable`, `ParticleSystem`, `FXList`,
//! `InGameUI`, `ControlBar`, menu callbacks, and the W3D frame-submission
//! boundary.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod ini;
mod ui;

pub use ui::{
    ControlBarArrowImage, ControlBarArrowVisual, GameClientUi, GameClientUiDispatcher,
    MainMenuGrowVisual, UiSpriteBatch, UiTransitionEvent, UiTransitionGroupDefinition,
    UiTransitionStyle, UiTransitionVisual, UiTransitionWindowDefinition, font_texture_key,
};

use std::{collections::HashMap, sync::Arc};

use sage_render::{
    GpuMaterialBatch, GpuMesh, GpuTexture, GpuTextureSet, MeshDraw, RenderError, RenderLighting,
    RenderPassKind, RenderScene, W3dPose, WgpuRenderer, decode_dds, decode_tga,
};
use sage_vfs::{VirtualFileSystem, normalize_vfs_path};
use winit::{dpi::PhysicalSize, window::Window};

/// Uploaded geometry and textures for one decoded W3D mesh.
pub struct PreparedW3dMesh {
    batches: Vec<GpuMaterialBatch>,
    textures: HashMap<String, GpuTexture>,
}

impl PreparedW3dMesh {
    /// Number of face-material batches created from the source W3D mesh.
    #[must_use]
    pub fn batch_count(&self) -> usize {
        self.batches.len()
    }

    /// Applies one evaluated hierarchy pose to every material batch.
    ///
    /// # Errors
    /// Returns an error when the hierarchy exceeds the bounded skinning palette.
    pub fn apply_pose(&self, renderer: &WgpuRenderer, pose: &W3dPose) -> Result<(), RenderError> {
        for batch in &self.batches {
            batch.mesh.set_skinning_matrices_with_visibility(
                renderer.queue(),
                &pose.skinning_matrices,
                &pose.visible,
            )?;
        }
        Ok(())
    }

    /// Updates the model transform on every material batch.
    pub fn set_transform(&self, renderer: &WgpuRenderer, transform: glam::Mat4) {
        for batch in &self.batches {
            batch.mesh.set_transform(renderer.queue(), transform);
        }
    }
}

/// One prepared W3D asset assigned to a specialized queue in the next scene.
pub struct PreparedMeshSubmission<'a> {
    /// Prepared mesh whose material batches should be submitted.
    pub mesh: &'a PreparedW3dMesh,
    /// Scene pass that receives all material batches for this mesh.
    pub pass: RenderPassKind,
}

/// Owns the renderer used by the game client's live presentation loop.
///
/// The client uploads W3D material passes, applies evaluated hierarchy poses,
/// and builds per-frame draw queues for the specialized renderer passes.
pub struct GameClientRenderer {
    renderer: WgpuRenderer,
}

impl GameClientRenderer {
    /// Creates the client presentation renderer for the supplied application window.
    ///
    /// # Errors
    /// Returns an error when adapter, device, surface, or swapchain initialization fails.
    pub async fn new(window: Arc<Window>) -> Result<Self, RenderError> {
        Ok(Self {
            renderer: WgpuRenderer::new(window).await?,
        })
    }

    /// Reconfigures the presentation surface after a physical window resize.
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        self.renderer.resize(size);
    }

    /// Decodes and uploads every material pass and referenced TGA/DDS texture.
    ///
    /// Texture paths are resolved through the same mounted virtual filesystem
    /// used for retail game assets and mods, with `Art/Textures/` prefix and
    /// basename-search parity with upstream `W3DFileSystem.cpp` `Set_Name`
    /// (`GeneralsMD` `GameClient`) and the UI texture resolver. Repeated texture
    /// names are only decoded and uploaded once.
    ///
    /// A referenced texture that cannot be resolved, decoded, or uploaded no
    /// longer fails the whole mesh: it is left out of the cache and binds the
    /// renderer's checker fallback texture at render time.
    ///
    /// # Errors
    /// Returns an error for malformed W3D geometry or invalid material passes.
    pub fn prepare_w3d_mesh(
        &self,
        mesh: &sage_w3d::W3dMesh,
        vfs: &VirtualFileSystem,
    ) -> Result<PreparedW3dMesh, RenderError> {
        let mut batches = Vec::new();
        for pass_index in 0..mesh.material_passes.len() {
            batches.extend(
                self.renderer
                    .upload_mesh_material_pass_batches(mesh, pass_index)?,
            );
        }
        let mut textures = HashMap::new();
        for batch in &batches {
            for name in batch.texture_stage_names.iter().flatten() {
                if textures.contains_key(name) {
                    continue;
                }
                // Missing/undecodable textures fall back to the renderer's
                // checker texture instead of failing the whole mesh.
                let Some(path) = resolve_w3d_texture_path(vfs, name) else {
                    continue;
                };
                let Ok(Some(bytes)) = vfs.read(&path) else {
                    continue;
                };
                let decoded = if bytes.starts_with(b"DDS ") {
                    decode_dds(&bytes)
                } else {
                    decode_tga(&bytes).or_else(|_| decode_dds(&bytes))
                };
                let Ok(decoded) = decoded else {
                    continue;
                };
                let attributes = mesh
                    .textures
                    .iter()
                    .find(|texture| texture.name == *name)
                    .and_then(|texture| texture.attributes);
                if let Ok(texture) = self.renderer.upload_w3d_texture(&decoded, attributes) {
                    textures.insert(name.to_owned(), texture);
                }
            }
        }
        Ok(PreparedW3dMesh { batches, textures })
    }

    /// Renders a prepared W3D mesh through a selected scene pass.
    ///
    /// # Errors
    /// Returns an error for invalid shader state, frame time, or surface failure.
    pub fn render_prepared_mesh(
        &mut self,
        clear: [f64; 4],
        mesh: &PreparedW3dMesh,
        pass: RenderPassKind,
        time_seconds: f32,
    ) -> Result<(), RenderError> {
        self.render_prepared_scene(
            clear,
            &[PreparedMeshSubmission { mesh, pass }],
            time_seconds,
            RenderLighting::default(),
        )
    }

    /// Renders a prepared W3D mesh with caller-supplied lighting and fog.
    ///
    /// # Errors
    /// Returns an error for invalid scene lighting, shader state, frame time, or surface failure.
    pub fn render_prepared_mesh_with_lighting(
        &mut self,
        clear: [f64; 4],
        mesh: &PreparedW3dMesh,
        pass: RenderPassKind,
        time_seconds: f32,
        lighting: RenderLighting,
    ) -> Result<(), RenderError> {
        self.render_prepared_scene(
            clear,
            &[PreparedMeshSubmission { mesh, pass }],
            time_seconds,
            lighting,
        )
    }

    /// Updates camera matrices and camera position for environment texture mapping.
    ///
    /// # Errors
    /// Returns an error if the camera position is non-finite.
    pub fn set_camera(
        &self,
        view_projection: glam::Mat4,
        position: glam::Vec3,
    ) -> Result<(), RenderError> {
        self.renderer.set_camera(view_projection, position)
    }

    /// Updates view and projection matrices for camera-space W3D texture mappers.
    ///
    /// # Errors
    /// Returns an error for non-finite camera data or a singular view matrix.
    pub fn set_camera_with_view(
        &self,
        view: glam::Mat4,
        view_projection: glam::Mat4,
        position: glam::Vec3,
    ) -> Result<(), RenderError> {
        self.renderer
            .set_camera_with_view(view_projection, view, position)
    }

    /// Uploads every stage of one W3D material pass.
    ///
    /// # Errors
    /// Returns an error for malformed geometry, invalid material references,
    /// or more than two texture stages in a retail WW3D2 material pass.
    pub fn upload_material_pass(
        &self,
        mesh: &sage_w3d::W3dMesh,
        pass_index: usize,
    ) -> Result<Vec<GpuMaterialBatch>, RenderError> {
        self.renderer
            .upload_mesh_material_pass_batches(mesh, pass_index)
    }

    /// Applies an evaluated hierarchy pose to an uploaded GPU mesh.
    ///
    /// # Errors
    /// Returns an error when the hierarchy exceeds the bounded skinning palette.
    pub fn apply_pose(&self, mesh: &GpuMesh, pose: &W3dPose) -> Result<(), RenderError> {
        mesh.set_skinning_matrices_with_visibility(
            self.renderer.queue(),
            &pose.skinning_matrices,
            &pose.visible,
        )
    }

    /// Submits prepared W3D meshes into all five renderer queues in one frame.
    ///
    /// Every texture stage is resolved independently from the prepared mesh cache;
    /// a missing optional stage binds the renderer's white fallback texture.
    ///
    /// # Errors
    /// Returns an error for invalid frame time, lighting, shader state, or surface failure.
    pub fn render_prepared_scene(
        &mut self,
        clear: [f64; 4],
        submissions: &[PreparedMeshSubmission<'_>],
        time_seconds: f32,
        lighting: RenderLighting,
    ) -> Result<(), RenderError> {
        self.render_prepared_scene_with_overlay(clear, submissions, time_seconds, lighting, &[])
    }

    /// Submits prepared W3D meshes followed by caller-provided 2D overlay sprites.
    ///
    /// Overlay sprites use the color-only sprite pass after every world pass, so
    /// retained WND controls can be composited over the active 3D scene in one
    /// surface presentation.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid frame time, lighting, shader state, or surface failure.
    pub fn render_prepared_scene_with_overlay(
        &mut self,
        clear: [f64; 4],
        submissions: &[PreparedMeshSubmission<'_>],
        time_seconds: f32,
        lighting: RenderLighting,
        overlay_sprites: &[MeshDraw<'_>],
    ) -> Result<(), RenderError> {
        // Stages whose texture failed to resolve/decode bind the checker
        // fallback rather than disappearing or failing the frame.
        let white = self.renderer.checker_texture();
        let mut texture_sets = Vec::<GpuTextureSet>::new();
        let mut queued = Vec::new();

        for submission in submissions {
            let mut texture_set_cache = HashMap::<Vec<Option<String>>, usize>::new();
            for batch in &submission.mesh.batches {
                let texture_set_index = if batch.stage_count > 0 {
                    let stage_names: Vec<Option<String>> = (0..4)
                        .map(|index| batch.texture_stage_names.get(index).cloned().flatten())
                        .collect();
                    let index = if let Some(index) = texture_set_cache.get(&stage_names) {
                        *index
                    } else {
                        let texture_at = |stage: usize| {
                            stage_names[stage]
                                .as_deref()
                                .and_then(|name| submission.mesh.textures.get(name))
                                .unwrap_or(white)
                        };
                        let set = self.renderer.create_texture_set([
                            texture_at(0),
                            texture_at(1),
                            texture_at(2),
                            texture_at(3),
                        ]);
                        let index = texture_sets.len();
                        texture_sets.push(set);
                        texture_set_cache.insert(stage_names, index);
                        index
                    };
                    Some(index)
                } else {
                    None
                };
                queued.push((submission.pass, batch, texture_set_index));
            }
        }

        let mut opaque = Vec::<MeshDraw<'_>>::new();
        let mut terrain = Vec::<MeshDraw<'_>>::new();
        let mut shadows = Vec::<MeshDraw<'_>>::new();
        let mut water = Vec::<MeshDraw<'_>>::new();
        let mut sprites = Vec::<MeshDraw<'_>>::new();
        for (kind, batch, texture_set_index) in queued {
            let draw = MeshDraw {
                mesh: &batch.mesh,
                texture: None,
                texture_set: texture_set_index.map(|index| &texture_sets[index]),
                shader: batch.shader,
                stage_count: batch.stage_count,
            };
            match kind {
                RenderPassKind::Opaque => opaque.push(draw),
                RenderPassKind::Terrain => terrain.push(draw),
                RenderPassKind::Shadow => shadows.push(draw),
                RenderPassKind::Water => water.push(draw),
                RenderPassKind::Sprite => sprites.push(draw),
            }
        }

        sprites.extend(overlay_sprites.iter().map(|draw| MeshDraw {
            mesh: draw.mesh,
            texture: draw.texture,
            texture_set: draw.texture_set,
            shader: draw.shader,
            stage_count: draw.stage_count,
        }));

        self.renderer.render_scene(
            clear,
            &RenderScene {
                opaque: &opaque,
                terrain: &terrain,
                shadows: &shadows,
                water: &water,
                sprites: &sprites,
                time_seconds,
                lighting,
            },
        )
    }

    /// Submits opaque, terrain, shadow, water, and sprite draw queues.
    ///
    /// # Errors
    /// Returns an error for invalid shader state or an unrecoverable surface failure.
    pub fn render(&mut self, clear: [f64; 4], scene: &RenderScene<'_>) -> Result<(), RenderError> {
        self.renderer.render_scene(clear, scene)
    }

    /// Updates the current scene's directional/ambient lighting and fog settings
    /// for subsequent W3D material batches.
    ///
    /// # Errors
    /// Returns an error for non-finite or invalid light/fog parameters.
    pub fn validate_lighting(lighting: RenderLighting) -> Result<(), RenderError> {
        lighting.validate()
    }

    /// Renders material batches using cached textures resolved by filename.
    ///
    /// # Errors
    /// Returns an error when material state or surface presentation is invalid.
    pub fn render_material_batches(
        &mut self,
        clear: [f64; 4],
        batches: &[GpuMaterialBatch],
        textures: &HashMap<String, GpuTexture>,
    ) -> Result<(), RenderError> {
        self.renderer
            .render_material_batches(clear, batches, textures)
    }

    /// Returns the underlying WGPU renderer for resource creation and diagnostics.
    #[must_use]
    pub fn renderer(&self) -> &WgpuRenderer {
        &self.renderer
    }
}

/// Candidate VFS paths for a W3D texture name, in resolution order.
///
/// Parity with `GeneralsMD` `W3DFileSystem.cpp` `Set_Name` (image files are
/// looked up under `Art/Textures/`, `TGA_DIR_PATH`) and the existing UI
/// `resolve_texture_path`: exact name first, extension completion when the
/// name has none, then the `Art/Textures/`-prefixed basename.
fn w3d_texture_candidates(name: &str) -> Vec<String> {
    let requested = normalize_vfs_path(name);
    if requested.is_empty() {
        return Vec::new();
    }
    let basename = requested.rsplit('/').next().unwrap_or(&requested);
    let has_extension = basename.contains('.');
    let mut candidates = vec![requested.clone()];
    if !has_extension {
        candidates.push(format!("{requested}.tga"));
        candidates.push(format!("{requested}.dds"));
    }
    candidates.push(format!("art/textures/{basename}"));
    if !has_extension {
        candidates.push(format!("art/textures/{basename}.tga"));
        candidates.push(format!("art/textures/{basename}.dds"));
    }
    candidates.dedup();
    candidates
}

/// Resolves a W3D texture name against the mounted VFS: direct candidate
/// paths first, then a case-insensitive basename search over mounted paths.
fn resolve_w3d_texture_path(vfs: &VirtualFileSystem, name: &str) -> Option<String> {
    let candidates = w3d_texture_candidates(name);
    if candidates.is_empty() {
        return None;
    }
    if let Some(path) = candidates.iter().find(|candidate| vfs.exists(candidate)) {
        return Some(path.clone());
    }
    let filename = candidates[0].rsplit('/').next()?;
    let has_extension = filename.contains('.');
    let wanted: Vec<String> = if has_extension {
        vec![filename.to_owned()]
    } else {
        vec![format!("{filename}.tga"), format!("{filename}.dds")]
    };
    vfs.virtual_paths()
        .find(|path| {
            wanted.iter().any(|name| {
                path.rsplit('/')
                    .next()
                    .is_some_and(|entry| entry.eq_ignore_ascii_case(name))
            })
        })
        .map(str::to_owned)
}

/// High-level menu screen states.
///
/// Online and Network are intentionally separate destinations: Online is the Steam-powered
/// internet multiplayer experience; Network preserves the existing local/direct network flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuScreen {
    /// Main menu.
    Main,
    /// Steam-powered online multiplayer: Steam lobbies, friends, and Steam networking.
    Online,
    /// Existing local/direct network multiplayer screen; its behavior is unchanged.
    Network,
    /// Skirmish setup screen.
    Skirmish,
    /// Replay browser.
    Replay,
    /// Options screen.
    Options,
}

impl MenuScreen {
    /// Destination opened by the Main Menu's Multiplayer button.
    ///
    /// The button opens Online. The separate Network entry remains available and unchanged.
    #[must_use]
    pub const fn multiplayer_destination() -> Self {
        Self::Online
    }
}

#[cfg(test)]
mod tests {
    use super::{MenuScreen, w3d_texture_candidates};

    #[test]
    fn multiplayer_opens_online_without_replacing_network() {
        assert_eq!(MenuScreen::multiplayer_destination(), MenuScreen::Online);
        assert_ne!(MenuScreen::multiplayer_destination(), MenuScreen::Network);
    }

    #[test]
    fn w3d_texture_candidates_prefer_exact_then_art_textures_basename() {
        assert_eq!(
            w3d_texture_candidates("Some\\Path\\Rock.TGA"),
            vec!["some/path/rock.tga", "art/textures/rock.tga"]
        );
        assert_eq!(
            w3d_texture_candidates("rock"),
            vec![
                "rock",
                "rock.tga",
                "rock.dds",
                "art/textures/rock",
                "art/textures/rock.tga",
                "art/textures/rock.dds"
            ]
        );
        assert_eq!(w3d_texture_candidates(""), Vec::<String>::new());
        assert_eq!(
            w3d_texture_candidates("../escape.tga"),
            Vec::<String>::new()
        );
    }
}
