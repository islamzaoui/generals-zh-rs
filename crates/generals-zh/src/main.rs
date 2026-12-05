//! Standalone entry point for Command & Conquer: Generals – Zero Hour (Rust Port).

#![warn(missing_docs)]

mod launch_config;
mod localization;
mod media;
mod media_audio;
mod ui_input;

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use game_client::{GameClientRenderer, GameClientUi, PreparedMeshSubmission, PreparedW3dMesh};
use glam::{Mat4, Vec3};
use launch_config::configure_launch;
use media::start_media;
use media_audio::LauncherAudio;
use sage_platform::{PlatformEventHandler, WindowConfig, WindowRuntime};
use sage_render::{RenderLighting, RenderPassKind, W3dAnimationRef, evaluate_pose};
use sage_vfs::{AssetDiscoveryOptions, VirtualFileSystem, discover_asset_locations};
use sage_ui::{WindowStatus, WindowStyle};
use sage_video::VideoPlayer;
use ui_input::{UiEventAdapter, UiShellCallbacks};
use sage_w3d::{W3dAnimation, W3dAsset, W3dCompressedAnimation, W3dHierarchy, parse_assets};
use tracing::{error, info, warn};
use winit::{dpi::PhysicalSize, window::Window};

enum LoadedAnimation {
    Classic(W3dAnimation),
    Compressed(W3dCompressedAnimation),
}

struct LoadedModel {
    mesh: PreparedW3dMesh,
    hierarchy: Option<W3dHierarchy>,
    animation: Option<LoadedAnimation>,
    center: Vec3,
    radius: f32,
}

struct ClientApplication {
    renderer: Option<GameClientRenderer>,
    model: Option<LoadedModel>,
    vfs: VirtualFileSystem,
    started_at: Instant,
    failed: Arc<AtomicBool>,
    audio: LauncherAudio,
    video: VideoPlayer,
    last_tick: Instant,
    focused: bool,
    ui: GameClientUi,
    ui_events: UiEventAdapter,
    ui_callbacks: UiShellCallbacks,
}

impl ClientApplication {
    fn load_main_menu_layout(&mut self, size: PhysicalSize<u32>) {
        if !self.ui.window_manager().roots().is_empty() {
            return;
        }
        let Some(path) = self.vfs.virtual_paths().find(|path| {
            path.to_ascii_lowercase().ends_with("mainmenu.wnd")
        }) else {
            warn!("No MainMenu.wnd was found in the mounted game assets");
            return;
        };
        let bytes = match self.vfs.read(path) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return,
            Err(failure) => {
                warn!(path, %failure, "Could not read MainMenu.wnd");
                return;
            }
        };
        let source = String::from_utf8_lossy(&bytes);
        let width = i32::try_from(size.width).unwrap_or(i32::MAX).max(1);
        let height = i32::try_from(size.height).unwrap_or(i32::MAX).max(1);
        let layout = match sage_ui::parse_layout(&source, width, height) {
            Ok(layout) => layout,
            Err(failure) => {
                warn!(path, %failure, "Could not parse MainMenu.wnd");
                return;
            }
        };
        let layout_id = self.ui.load_layout(&layout, &mut self.ui_callbacks);
        let tab_order: Vec<_> = self.ui.window_manager().draw_order().into_iter().filter(|id| {
            self.ui.window_manager().window(*id).is_some_and(|window| {
                window.status().contains(WindowStatus::TABSTOP)
                    || window.definition().style.contains(WindowStyle::TABSTOP)
            })
        }).collect();
        if let Err(failure) = self.ui.register_tab_order(&tab_order) {
            warn!(%failure, "Could not register Main Menu keyboard traversal order");
        } else if let Some(first) = tab_order.first() {
            if let Err(failure) = self.ui.set_focus(Some(*first), &mut self.ui_callbacks) {
                warn!(%failure, "Could not set initial Main Menu keyboard focus");
            }
        }
        info!(path, windows = self.ui.window_manager().draw_order().len(), "Loaded MainMenu.wnd into the retained UI runtime");
        let _ = layout_id;
    }

    /// Advances audio and video with the frame clock and moves the listener with the camera.
    fn tick_media(&mut self) {
        let now = Instant::now();
        let elapsed = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;
        self.audio.tick(elapsed);
        self.video.update(elapsed);
        self.decode_movie_frame();
        if self.video.stream_count() > 0 && !self.video.is_playing() {
            info!("Movie finished; closing the video stream");
            self.video.close_all_streams();
        }
    }

    /// Decodes and advances the open movie, the way `VideoPlayer::update` feeds the device.
    ///
    /// Frame presentation (a full-screen quad upload) belongs to the shell's drawable path, which
    /// arrives with the `.wnd` window manager in Phase 3.2; until then the launcher runs the real
    /// decode path and stops a movie this build cannot decode instead of spinning on it.
    fn decode_movie_frame(&mut self) {
        let Some(stream) = self.video.first_stream() else {
            return;
        };
        if !stream.is_frame_ready() {
            return;
        }
        let name = stream.name().to_owned();
        let outcome = stream.frame_decompress();
        let mut failed = false;
        match outcome {
            Ok(()) => stream.frame_next(),
            Err(failure) => {
                warn!(%failure, movie = %name, "Movie cannot be decoded; closing the stream");
                failed = true;
            }
        }
        if failed {
            self.video.close_all_streams();
        }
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

    fn render_model(&mut self) {
        let (Some(renderer), Some(model)) = (self.renderer.as_mut(), self.model.as_ref()) else {
            return;
        };
        let elapsed = self.started_at.elapsed().as_secs_f32();
        if let Some(hierarchy) = model.hierarchy.as_ref() {
            let animation = model.animation.as_ref().map(|animation| match animation {
                LoadedAnimation::Classic(animation) => W3dAnimationRef::Classic(animation),
                LoadedAnimation::Compressed(animation) => W3dAnimationRef::Compressed(animation),
            });
            match evaluate_pose(hierarchy, animation, elapsed) {
                Ok(pose) => {
                    if let Err(failure) = model.mesh.apply_pose(renderer.renderer(), &pose) {
                        error!(%failure, "Could not upload the current W3D hierarchy pose");
                        self.failed.store(true, Ordering::Release);
                        return;
                    }
                }
                Err(failure) => {
                    error!(%failure, "Could not evaluate the current W3D hierarchy pose");
                    self.failed.store(true, Ordering::Release);
                    return;
                }
            }
        }
        let lighting = RenderLighting {
            direction_to_light: [0.35, -0.45, 0.82],
            directional_color: [0.85, 0.82, 0.76],
            ambient_color: [0.32, 0.34, 0.38],
            fog_color: [0.12, 0.16, 0.21, 1.0],
            fog_start: model.radius * 4.0,
            fog_end: model.radius * 30.0,
            fog_enabled: false,
        };
        if let Err(failure) = renderer.render_prepared_scene(
            [0.025, 0.035, 0.055, 1.0],
            &[PreparedMeshSubmission {
                mesh: &model.mesh,
                pass: RenderPassKind::Opaque,
            }],
            elapsed,
            lighting,
        ) {
            error!(%failure, "Game-client W3D frame submission failed");
            self.failed.store(true, Ordering::Release);
        }
    }
}

impl PlatformEventHandler for ClientApplication {
    fn resumed_shared(&mut self, window: Arc<Window>) {
        if self.focused {
            self.audio.resume();
            self.video.regain_focus();
        }
        self.load_main_menu_layout(window.inner_size());
        match pollster::block_on(GameClientRenderer::new(window.clone())) {
            Ok(renderer) => {
                info!("WGPU renderer initialized for the live game client");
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

    fn window_event(&mut self, _window: &Window, event: &winit::event::WindowEvent) {
        if let Err(failure) = self.ui_events.route(&mut self.ui, &mut self.ui_callbacks, event) {
            warn!(%failure, "Could not route native input to retained UI");
        }
    }

    fn resized(&mut self, _window: &Window, size: PhysicalSize<u32>) {
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.resize(size);
        }
        self.update_camera(size);
    }

    fn focused(&mut self, focused: bool) {
        self.focused = focused;
        self.audio.set_focused(focused);
        if focused {
            self.video.regain_focus();
        } else {
            self.video.lose_focus();
        }
    }

    fn redraw_requested(&mut self, _window: &Window) {
        self.tick_media();
        if self.model.is_some() {
            self.render_model();
            return;
        }
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        if let Err(failure) = renderer.render(
            [0.025, 0.035, 0.055, 1.0],
            &sage_render::RenderScene {
                opaque: &[],
                terrain: &[],
                shadows: &[],
                water: &[],
                sprites: &[],
                time_seconds: self.started_at.elapsed().as_secs_f32(),
                lighting: RenderLighting::default(),
            },
        ) {
            error!(%failure, "Empty game-client frame submission failed");
            self.failed.store(true, Ordering::Release);
        }
    }

    fn suspended(&mut self) {
        self.audio.suspend();
        self.video.lose_focus();
        self.renderer = None;
        self.model = None;
    }

    fn exiting(&mut self) {
        self.ui.window_manager_mut().destroy_all(&mut self.ui_callbacks);
        self.audio.suspend();
        self.video.deinit();
        info!(
            movies = self.video.num_videos(),
            streams = self.video.stream_count(),
            audio_playing = self.audio.playing_count(),
            "Stopping audio and video before exit"
        );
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

    let failed = Arc::new(AtomicBool::new(false));
    let handler = ClientApplication {
        renderer: None,
        model: None,
        vfs,
        started_at: Instant::now(),
        failed: failed.clone(),
        audio,
        video,
        last_tick: Instant::now(),
        focused: true,
        ui: GameClientUi::new(),
        ui_events: UiEventAdapter::default(),
        ui_callbacks: UiShellCallbacks,
    };
    let window = WindowConfig {
        title: localization::window_title(&game_text, &WindowConfig::default().title),
        width: f64::from(resolution.width),
        height: f64::from(resolution.height),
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
