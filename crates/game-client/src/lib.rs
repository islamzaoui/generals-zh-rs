//! GeneralsMD client presentation: Drawable, ParticleSystem, FXList, InGameUI,
//! ControlBar, menu callbacks, and the W3D frame-submission boundary.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

use std::{collections::HashMap, sync::Arc};

use sage_render::{GpuMaterialBatch, GpuMesh, GpuTexture, RenderError, RenderScene, W3dPose, WgpuRenderer};
use winit::{dpi::PhysicalSize, window::Window};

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
        Ok(Self { renderer: WgpuRenderer::new(window).await? })
    }

    /// Reconfigures the presentation surface after a physical window resize.
    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        self.renderer.resize(size);
    }

    /// Uploads every stage of one W3D material pass.
    ///
    /// # Errors
    /// Returns an error for malformed geometry, invalid material references,
    /// or more than four texture stages.
    pub fn upload_material_pass(
        &self,
        mesh: &sage_w3d::W3dMesh,
        pass_index: usize,
    ) -> Result<Vec<GpuMaterialBatch>, RenderError> {
        self.renderer.upload_mesh_material_pass_batches(mesh, pass_index)
    }

    /// Applies an evaluated hierarchy pose to an uploaded GPU mesh.
    ///
    /// # Errors
    /// Returns an error when the hierarchy exceeds the bounded skinning palette.
    pub fn apply_pose(&self, mesh: &GpuMesh, pose: &W3dPose) -> Result<(), RenderError> {
        mesh.set_skinning_matrices(self.renderer.queue(), &pose.skinning_matrices)
    }

    /// Submits opaque, terrain, shadow, water, and sprite draw queues.
    ///
    /// # Errors
    /// Returns an error for invalid shader state or an unrecoverable surface failure.
    pub fn render(&mut self, clear: [f64; 4], scene: &RenderScene<'_>) -> Result<(), RenderError> {
        self.renderer.render_scene(clear, scene)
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
        self.renderer.render_material_batches(clear, batches, textures)
    }

    /// Returns the underlying WGPU renderer for resource creation and diagnostics.
    #[must_use]
    pub fn renderer(&self) -> &WgpuRenderer {
        &self.renderer
    }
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
    use super::MenuScreen;

    #[test]
    fn multiplayer_opens_online_without_replacing_network() {
        assert_eq!(MenuScreen::multiplayer_destination(), MenuScreen::Online);
        assert_ne!(MenuScreen::multiplayer_destination(), MenuScreen::Network);
    }
}
