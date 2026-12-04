//! Standalone entry point for Command & Conquer: Generals – Zero Hour (Rust Port).

#![warn(missing_docs)]

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use game_client::GameClientRenderer;
use sage_platform::{PlatformEventHandler, WindowConfig, WindowRuntime};
use sage_render::{MeshDraw, RenderScene};
use sage_vfs::{AssetDiscoveryOptions, VirtualFileSystem, discover_asset_locations};
use tracing::{error, info};
use winit::{dpi::PhysicalSize, window::Window};

struct ClientApplication {
    renderer: Option<GameClientRenderer>,
    failed: Arc<AtomicBool>,
}

impl PlatformEventHandler for ClientApplication {
    fn resumed_shared(&mut self, window: Arc<Window>) {
        match pollster::block_on(GameClientRenderer::new(window)) {
            Ok(renderer) => {
                info!("WGPU renderer initialized for the live game client");
                self.renderer = Some(renderer);
            }
            Err(failure) => {
                error!(%failure, "Could not initialize the game renderer");
                self.failed.store(true, Ordering::Release);
            }
        }
    }

    fn resized(&mut self, _window: &Window, size: PhysicalSize<u32>) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.resize(size);
        }
    }

    fn redraw_requested(&mut self, _window: &Window) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let empty: [MeshDraw<'_>; 0] = [];
        let scene = RenderScene {
            opaque: &empty,
            terrain: &empty,
            shadows: &empty,
            water: &empty,
            sprites: &empty,
        };
        if let Err(failure) = renderer.render([0.025, 0.035, 0.055, 1.0], &empty) {
            error!(%failure, "Game-client frame submission failed");
            self.failed.store(true, Ordering::Release);
        }
        // The scene queue is ready for the drawable and UI submissions added
        // by the subsequent game-client phases.
        let _ = scene;
    }

    fn suspended(&mut self) {
        self.renderer = None;
    }

    fn exit_requested(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    info!(
        "Starting generals-zh (1:1 port baseline: TheSuperHackers/GeneralsGameCode weekly-2026-11-27)"
    );

    let options = match AssetDiscoveryOptions::from_process_args() {
        Ok(options) => options,
        Err(failure) => {
            error!(%failure, "Invalid asset discovery command-line options");
            std::process::exit(2);
        }
    };
    let locations = match discover_asset_locations(options) {
        Ok(locations) => locations,
        Err(failure) => {
            error!(%failure, "Could not locate or validate Generals and Zero Hour assets");
            std::process::exit(1);
        }
    };

    let mut vfs = VirtualFileSystem::default();
    if let Err(failure) = vfs.mount_asset_locations(&locations) {
        error!(%failure, "Could not mount game assets");
        std::process::exit(1);
    }

    info!(
        generals_dir = %locations.generals_dir.display(),
        zero_hour_dir = %locations.zero_hour_dir.display(),
        mods_dir = %locations.mods_dir.display(),
        user_maps_dir = ?locations.user_maps_dir,
        mount_count = vfs.mounts().len(),
        indexed_file_count = vfs.len(),
        "Game asset VFS initialized"
    );

    let failed = Arc::new(AtomicBool::new(false));
    let handler = ClientApplication { renderer: None, failed: failed.clone() };
    if let Err(failure) = WindowRuntime::run(WindowConfig::default(), handler) {
        error!(%failure, "Game window event loop failed");
        std::process::exit(1);
    }
    if failed.load(Ordering::Acquire) {
        std::process::exit(1);
    }
}
