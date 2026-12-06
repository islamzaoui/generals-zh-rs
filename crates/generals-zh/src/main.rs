//! Standalone entry point for Command & Conquer: Generals – Zero Hour (Rust Port).

#![warn(missing_docs)]

mod launch_config;
mod localization;
mod media;
mod media_audio;
mod ui_assets;
mod ui_cursors;
mod ui_fonts;
mod ui_input;
mod ui_render;
mod ui_transitions;
mod video_presentation;

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use game_client::{GameClientRenderer, GameClientUi, PreparedW3dMesh};
use glam::{Mat4, Vec3};
use launch_config::configure_launch;
use media::start_media;
use media_audio::LauncherAudio;
use sage_platform::{PlatformEventHandler, WindowConfig, WindowRuntime};
use sage_ui::GameText;
use sage_vfs::{AssetDiscoveryOptions, VirtualFileSystem, discover_asset_locations};
use sage_w3d::{W3dAnimation, W3dAsset, W3dCompressedAnimation, W3dHierarchy, parse_assets};
use tracing::{error, info, warn};
use ui_assets::UiImageAssets;
use ui_cursors::UiCursorAssets;
use ui_fonts::UiFontAssets;
use ui_input::{UiEventAdapter, UiShellCallbacks, apply_main_menu_commands};
use video_presentation::VideoPresentation;
use winit::{
    dpi::PhysicalSize,
    event_loop::ActiveEventLoop,
    window::{Fullscreen, Window},
};

pub(crate) enum LoadedAnimation {
    Classic(W3dAnimation),
    Compressed(W3dCompressedAnimation),
}

pub(crate) struct LoadedModel {
    pub(crate) mesh: PreparedW3dMesh,
    pub(crate) hierarchy: Option<W3dHierarchy>,
    pub(crate) animation: Option<LoadedAnimation>,
    pub(crate) center: Vec3,
    pub(crate) radius: f32,
}

struct ClientApplication {
    renderer: Option<GameClientRenderer>,
    model: Option<LoadedModel>,
    vfs: VirtualFileSystem,
    started_at: Instant,
    failed: Arc<AtomicBool>,
    audio: LauncherAudio,
    video: VideoPresentation,
    last_tick: Instant,
    focused: bool,
    ui: GameClientUi,
    ui_events: UiEventAdapter,
    ui_callbacks: UiShellCallbacks,
    game_text: GameText,
    ui_images: UiImageAssets,
    ui_fonts: Option<UiFontAssets>,
    ui_cursors: UiCursorAssets,
}

impl ClientApplication {
    /// Advances media playback, frame presentation, and the retained UI transition clock.
    fn tick_media(&mut self) {
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;
        self.audio.tick(elapsed);
        // Movie audio goes straight to the audio manager in the tick it is decoded; the
        // sink borrows audio only for this call and the manager drops chunks while muted.
        let audio = &mut self.audio;
        self.video.tick_with_audio(
            elapsed,
            self.renderer.as_ref(),
            &mut self.ui_images,
            &mut |chunk| {
                audio.play_movie_pcm(&chunk.samples, chunk.sample_rate, chunk.channels);
            },
        );
        self.ui.advance_transitions(elapsed.as_secs_f32() * 30.0);
        self.audio
            .play_transition_events(self.ui.take_transition_events());
    }

    fn update_camera(&mut self, size: PhysicalSize<u32>) {
        let (Some(renderer), Some(model)) = (self.renderer.as_ref(), self.model.as_ref()) else {
            return;
        };
        // Window sizes are u32 pixel counts; f32 represents every integer up to
        // 2^24 exactly, which is larger than any supported window dimension.
        #[allow(clippy::cast_precision_loss)]
        let aspect = size.width.max(1) as f32 / size.height.max(1) as f32;
        let radius = model.radius.max(0.25);
        let eye = Vec3::new(radius * 2.5, -radius * 3.5, radius * 1.7);
        let forward = (Vec3::ZERO - eye).normalize_or_zero().to_array();
        self.audio.set_listener(eye.to_array(), forward);
        let view = Mat4::look_at_rh(eye, Vec3::ZERO, Vec3::Z);
        let projection = Mat4::perspective_rh(
            50.0_f32.to_radians(),
            aspect,
            (radius * 0.005).max(0.001),
            radius * 40.0,
        );
        if let Err(failure) = renderer.set_camera_with_view(view, projection * view, eye) {
            error!(%failure, "Could not update the W3D scene camera");
            self.failed.store(true, Ordering::Release);
        }
    }

    fn load_first_renderable_mesh(&self, renderer: &GameClientRenderer) -> Option<LoadedModel> {
        for path in self.vfs.virtual_paths().filter(|path| {
            Path::new(*path)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("w3d"))
        }) {
            let bytes = match self.vfs.read(path) {
                Ok(Some(bytes)) => bytes,
                Ok(None) => continue,
                Err(failure) => {
                    warn!(path, %failure, "Could not read candidate W3D asset");
                    continue;
                }
            };
            let assets = match parse_assets(&bytes) {
                Ok(assets) => assets,
                Err(failure) => {
                    warn!(path, %failure, "Skipping malformed W3D asset");
                    continue;
                }
            };
            let Some(source_mesh) = assets.iter().find_map(|asset| match asset {
                W3dAsset::Mesh(mesh)
                    if !mesh.vertices.is_empty()
                        && !mesh.triangles.is_empty()
                        && !mesh.material_passes.is_empty() =>
                {
                    Some(mesh.clone())
                }
                _ => None,
            }) else {
                continue;
            };

            let hierarchy = assets.iter().find_map(|asset| match asset {
                W3dAsset::Hierarchy(hierarchy)
                    if hierarchy
                        .name
                        .eq_ignore_ascii_case(&source_mesh.container_name) =>
                {
                    Some(hierarchy.clone())
                }
                _ => None,
            });
            let animation = hierarchy.as_ref().and_then(|hierarchy| {
                assets.iter().find_map(|asset| match asset {
                    W3dAsset::Animation(animation)
                        if animation
                            .hierarchy_name
                            .eq_ignore_ascii_case(&hierarchy.name) =>
                    {
                        Some(LoadedAnimation::Classic(animation.clone()))
                    }
                    W3dAsset::CompressedAnimation(animation)
                        if animation
                            .hierarchy_name
                            .eq_ignore_ascii_case(&hierarchy.name) =>
                    {
                        Some(LoadedAnimation::Compressed(animation.clone()))
                    }
                    _ => None,
                })
            });

            let prepared = match renderer.prepare_w3d_mesh(&source_mesh, &self.vfs) {
                Ok(prepared) if prepared.batch_count() > 0 => prepared,
                Ok(_) => continue,
                Err(failure) => {
                    warn!(path, %failure, "Skipping W3D mesh that cannot be prepared");
                    continue;
                }
            };

            let center = Vec3::from_array(source_mesh.sphere_center);
            let bounds =
                Vec3::from_array(source_mesh.bounds_max) - Vec3::from_array(source_mesh.bounds_min);
            let radius = if source_mesh.sphere_radius.is_finite() && source_mesh.sphere_radius > 0.0
            {
                source_mesh.sphere_radius
            } else {
                (bounds.length() * 0.5).max(0.5)
            };
            info!(
                path,
                mesh = %source_mesh.name,
                batches = prepared.batch_count(),
                has_hierarchy = hierarchy.is_some(),
                has_animation = animation.is_some(),
                "Loaded first renderable W3D model from the mounted game assets"
            );
            return Some(LoadedModel {
                mesh: prepared,
                hierarchy,
                animation,
                center,
                radius,
            });
        }
        None
    }
}

impl PlatformEventHandler for ClientApplication {
    fn resumed_shared(&mut self, window: Arc<Window>) {
        if self.focused {
            self.audio.resume();
            self.video.player_mut().regain_focus();
        }
        ui_input::load_main_menu_layout(
            &self.vfs,
            &mut self.ui,
            &mut self.ui_callbacks,
            window.inner_size(),
            &self.game_text,
        );
        match pollster::block_on(GameClientRenderer::new(window.clone())) {
            Ok(renderer) => {
                info!("WGPU renderer initialized for the live game client");
                if self.ui_fonts.is_none() {
                    let size = window.inner_size();
                    self.ui_fonts = Some(UiFontAssets::load(
                        &self.vfs,
                        &self.ui,
                        [size.width.max(1), size.height.max(1)],
                    ));
                }
                self.ui_images.upload_gpu(&renderer);
                if let Some(fonts) = self.ui_fonts.as_ref() {
                    fonts.upload_gpu(&renderer, &mut self.ui_images);
                }
                self.video.restore_texture(&renderer, &mut self.ui_images);
                self.model = self.load_first_renderable_mesh(&renderer);
                if let Some(model) = &self.model {
                    model
                        .mesh
                        .set_transform(renderer.renderer(), Mat4::from_translation(-model.center));
                    self.renderer = Some(renderer);
                    self.update_camera(window.inner_size());
                    info!("W3D scene rendering is ready");
                } else {
                    warn!(
                        "No renderable W3D mesh with supported material passes was found; showing the empty scene"
                    );
                    self.renderer = Some(renderer);
                }
            }
            Err(failure) => {
                error!(%failure, "Could not initialize the game renderer");
                self.failed.store(true, Ordering::Release);
            }
        }
    }

    fn window_event(&mut self, window: &Window, event: &winit::event::WindowEvent) {
        if let Err(failure) = self
            .ui_events
            .route(&mut self.ui, &mut self.ui_callbacks, event)
        {
            warn!(%failure, "Could not route native input to retained UI");
        }
        apply_main_menu_commands(
            &mut self.ui,
            &mut self.ui_callbacks,
            &self.vfs,
            window.inner_size(),
            &self.game_text,
        );
    }

    fn window_event_with_loop(
        &mut self,
        event_loop: &ActiveEventLoop,
        window: &Window,
        event: &winit::event::WindowEvent,
    ) {
        self.window_event(window, event);
        self.ui_cursors
            .apply(event_loop, window, self.started_at.elapsed());
    }

    fn about_to_wait(&mut self, _window: &Window) {
        self.ui.update(&mut self.ui_callbacks);
    }

    fn about_to_wait_with_loop(&mut self, event_loop: &ActiveEventLoop, window: &Window) {
        self.about_to_wait(window);
        self.ui_cursors
            .apply(event_loop, window, self.started_at.elapsed());
    }

    fn resized(&mut self, _window: &Window, size: PhysicalSize<u32>) {
        // The platform layer already suppresses 0x0 forwards; guard here
        // too so a minimized size can never reach the renderer.
        if size.width == 0 || size.height == 0 {
            return;
        }
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.resize(size);
        }
        self.update_camera(size);
    }

    fn focused(&mut self, focused: bool) {
        self.focused = focused;
        self.audio.set_focused(focused);
        if focused {
            self.video.player_mut().regain_focus();
        } else {
            self.video.player_mut().lose_focus();
        }
    }

    fn redraw_requested(&mut self, window: &Window) {
        self.tick_media();
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let elapsed = self.started_at.elapsed().as_secs_f32();
        let size = window.inner_size();
        if let Some(frame) = self.video.frame() {
            ui_render::render_video_frame(
                renderer,
                size,
                elapsed,
                frame,
                &self.ui_images,
                &self.failed,
            );
        } else if let Some(model) = self.model.as_ref() {
            ui_render::render_model(
                &self.ui,
                renderer,
                model,
                size,
                elapsed,
                &self.ui_images,
                self.ui_fonts.as_ref(),
                &self.failed,
            );
        } else {
            ui_render::render_empty_scene(
                &self.ui,
                renderer,
                size,
                elapsed,
                &self.ui_images,
                self.ui_fonts.as_ref(),
                &self.failed,
            );
        }
    }

    fn suspended(&mut self) {
        self.audio.suspend();
        self.video.player_mut().lose_focus();
        self.renderer = None;
        self.model = None;
    }

    fn exiting(&mut self) {
        self.ui
            .window_manager_mut()
            .destroy_all(&mut self.ui_callbacks);
        self.audio.suspend();
        self.video.player_mut().deinit();
        info!(
            movies = self.video.player().num_videos(),
            streams = self.video.player().stream_count(),
            audio_playing = self.audio.playing_count(),
            "Stopping audio and video before exit"
        );
    }

    fn exit_requested(&self) -> bool {
        self.failed.load(Ordering::Acquire) || self.ui_callbacks.quit_requested()
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    info!(
        "Starting generals-zh (1:1 port baseline: TheSuperHackers/GeneralsGameCode weekly-2026-11-20)"
    );

    let (command_line, global_data, preferences) = configure_launch();
    let resolution = global_data.resolution();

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

    let (audio, video) = start_media(&command_line, preferences.as_ref(), &vfs);
    let game_text = localization::load_game_text(&vfs, localization::DEFAULT_LANGUAGE);

    if !command_line.interactive() {
        info!("Headless run requested; assets are mounted, skipping the window event loop");
        return;
    }

    let ui_images = UiImageAssets::load(&vfs);
    let ui_cursors = UiCursorAssets::load(&vfs);
    let window_title = localization::window_title(&game_text, &WindowConfig::default().title);
    let failed = Arc::new(AtomicBool::new(false));
    let handler = ClientApplication {
        renderer: None,
        model: None,
        vfs,
        started_at: Instant::now(),
        failed: failed.clone(),
        audio,
        video: VideoPresentation::new(video),
        last_tick: Instant::now(),
        focused: true,
        ui: GameClientUi::new(),
        ui_events: UiEventAdapter::default(),
        ui_callbacks: UiShellCallbacks::default(),
        game_text,
        ui_images,
        ui_fonts: None,
        ui_cursors,
    };
    let window = WindowConfig {
        title: window_title,
        width: f64::from(resolution.width),
        height: f64::from(resolution.height),
        // GlobalData windowed (`-win` wins over `-fullscreen` upstream).
        fullscreen: if global_data.windowed() {
            None
        } else {
            Some(Fullscreen::Borderless(None))
        },
        frame_interval: global_data
            .frame_rate_limit()
            .map(|limit| Duration::from_secs_f64(1.0 / f64::from(limit))),
        ..WindowConfig::default()
    };
    if let Err(failure) = WindowRuntime::run(window, handler) {
        error!(%failure, "Game window event loop failed");
        std::process::exit(1);
    }
    if failed.load(Ordering::Acquire) {
        std::process::exit(1);
    }
}
