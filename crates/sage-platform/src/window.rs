//! Ported from: Core/GameEngineDevice/Source/Win32Device/Common/Win32GameEngine.cpp, Core/GameEngineDevice/Source/Win32Device/GameClient/Win32DIKeyboard.cpp, and Win32DIMouse.cpp.
//! Desktop window creation, event dispatch, and input capture.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use tracing::warn;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{DeviceEvent, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{CursorGrabMode, Fullscreen, Window, WindowAttributes, WindowId},
};

use crate::PlatformError;

mod pacing;

use pacing::WaitDecision;

/// Returns true for a zero (minimized) physical size.
///
/// A minimized window reports `0x0`; forwarding that size to a renderer or
/// forwarding redraws for it is never useful, so the platform layer
/// suppresses both while minimized (upstream spins in `serviceWindowsOS`
/// while the window is iconic instead).
#[must_use]
pub(crate) fn is_zero_size(size: PhysicalSize<u32>) -> bool {
    size.width == 0 || size.height == 0
}

/// Initial desktop window configuration.
#[derive(Debug, Clone)]
pub struct WindowConfig {
    /// Window title.
    pub title: String,
    /// Initial logical width in points.
    pub width: f64,
    /// Initial logical height in points.
    pub height: f64,
    /// Whether the user may resize the window.
    pub resizable: bool,
    /// Whether the cursor remains visible.
    pub cursor_visible: bool,
    /// Optional cursor capture mode for relative mouse input.
    pub cursor_grab: Option<CursorGrabMode>,
    /// Fullscreen mode; `None` is windowed. The launcher maps
    /// `GlobalData::windowed` (`-win`/`-fullscreen`) onto this field.
    pub fullscreen: Option<Fullscreen>,
    /// Target update/redraw interval; `None` waits only for OS events.
    pub frame_interval: Option<Duration>,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Command & Conquer: Generals – Zero Hour".to_owned(),
            width: 1280.0,
            height: 720.0,
            resizable: true,
            cursor_visible: true,
            cursor_grab: None,
            fullscreen: None,
            frame_interval: Some(Duration::from_millis(16)),
        }
    }
}

impl WindowConfig {
    fn validate(&self) -> Result<(), PlatformError> {
        if !self.width.is_finite()
            || !self.height.is_finite()
            || self.width <= 0.0
            || self.height <= 0.0
        {
            return Err(PlatformError::InvalidWindowSize);
        }
        if self
            .frame_interval
            .is_some_and(|interval| interval.is_zero())
        {
            return Err(PlatformError::InvalidFrameInterval);
        }
        Ok(())
    }
}

/// Receives window and raw device events from the platform event loop.
///
/// Implementations should enqueue input for the game client; they should not
/// mutate deterministic simulation state from the operating-system callback.
pub trait PlatformEventHandler {
    /// Called whenever the application resumes and its window is available.
    fn resumed(&mut self, _window: &Window) {}

    /// Called with a shared window handle suitable for creating a GPU surface.
    fn resumed_shared(&mut self, _window: Arc<Window>) {}

    /// Called for events associated with the application window.
    fn window_event(&mut self, _window: &Window, _event: &WindowEvent) {}

    /// Called for window events with access to the active event loop.
    ///
    /// The default preserves the original callback. Handlers that create
    /// platform-owned resources (for example custom cursors) can override it.
    fn window_event_with_loop(
        &mut self,
        _event_loop: &ActiveEventLoop,
        window: &Window,
        event: &WindowEvent,
    ) {
        self.window_event(window, event);
    }

    /// Called when the window receives a redraw request.
    fn redraw_requested(&mut self, _window: &Window) {}

    /// Called for raw device events, including relative mouse motion.
    fn device_event(&mut self, _event: &DeviceEvent) {}

    /// Called for typed IME events forwarded from the platform.
    ///
    /// The default ignores them; composition handling is Phase 3.2.
    fn ime_event(&mut self, _event: crate::PlatformImeEvent) {}

    /// Called when the physical framebuffer size changes.
    fn resized(&mut self, _window: &Window, _size: winit::dpi::PhysicalSize<u32>) {}

    /// Called when the operating system changes the display scale factor.
    fn scale_factor_changed(&mut self, _window: &Window, _scale_factor: f64) {}

    /// Called when keyboard focus enters or leaves the window.
    fn focused(&mut self, _focused: bool) {}

    /// Called before the event loop waits for more events.
    fn about_to_wait(&mut self, _window: &Window) {}

    /// Called before waiting, with access to the active event loop.
    fn about_to_wait_with_loop(&mut self, _event_loop: &ActiveEventLoop, window: &Window) {
        self.about_to_wait(window);
    }

    /// Returns whether the game requested a graceful application exit.
    fn exit_requested(&self) -> bool {
        false
    }

    /// Called when the application is suspended.
    fn suspended(&mut self) {}

    /// Called when the user asks to close the window (`WM_CLOSE`).
    ///
    /// Return `true` to exit the event loop (the default, mirroring
    /// upstream where close terminates the app) or `false` to veto the
    /// close and keep running.
    fn close_requested(&mut self) -> bool {
        true
    }

    /// Called once when the event loop is about to exit, before the handler is dropped.
    ///
    /// Upstream releases the audio and video devices from `GameEngine::shutdown`; this is the
    /// port's equivalent hook, so subsystems do not rely on `Drop` order to stop playing.
    fn exiting(&mut self) {}
}

/// Owns the desktop event loop and dispatches events to a game-facing handler.
pub struct WindowRuntime;

impl WindowRuntime {
    /// Creates a high-DPI-aware window and runs the platform event loop.
    ///
    /// The event loop owns the calling thread until the handler requests exit
    /// by closing the window or the operating system terminates the process.
    ///
    /// # Errors
    ///
    /// Returns an error if event-loop creation, window creation, or
    /// event-loop execution fails. Cursor-capture failures are logged and
    /// retried on the next focus regain instead of failing startup.
    pub fn run<H: PlatformEventHandler>(
        config: WindowConfig,
        handler: H,
    ) -> Result<(), PlatformError> {
        config.validate()?;
        let event_loop = EventLoop::new()?;
        let initial_control_flow = match config.frame_interval {
            Some(interval) => ControlFlow::WaitUntil(Instant::now() + interval),
            None => ControlFlow::Wait,
        };
        event_loop.set_control_flow(initial_control_flow);
        event_loop.listen_device_events(winit::event_loop::DeviceEvents::WhenFocused);
        let next_redraw = config
            .frame_interval
            .map(|interval| Instant::now() + interval);
        let mut app = WindowApplication {
            config,
            handler,
            window: None,
            failure: None,
            next_redraw,
            minimized: false,
        };
        event_loop.run_app(&mut app)?;
        if let Some(error) = app.failure {
            return Err(error);
        }
        Ok(())
    }
}

struct WindowApplication<H> {
    config: WindowConfig,
    handler: H,
    window: Option<Arc<Window>>,
    failure: Option<PlatformError>,
    next_redraw: Option<Instant>,
    minimized: bool,
}

impl<H: PlatformEventHandler> ApplicationHandler for WindowApplication<H> {
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            let (request_redraw, advanced) = pacing::on_resume_time_reached(
                self.minimized,
                self.next_redraw,
                self.config.frame_interval,
                Instant::now(),
            );
            self.next_redraw = advanced;
            if request_redraw {
                if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
            }
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !pacing::should_create_window(self.window.is_some()) {
            return;
        }

        let attributes: WindowAttributes = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(self.config.width, self.config.height))
            .with_resizable(self.config.resizable)
            .with_fullscreen(self.config.fullscreen.clone());

        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                self.failure = Some(PlatformError::WindowInit(error.to_string()));
                event_loop.exit();
                return;
            }
        };

        window.set_cursor_visible(self.config.cursor_visible);
        if let Some(mode) = self.config.cursor_grab {
            if let Err(error) = window.set_cursor_grab(mode) {
                // Non-fatal: some platforms cannot grab before the window
                // is focused. Log and retry on the next focus regain.
                warn!(%error, ?mode, "Could not capture the cursor; continuing without capture");
            }
        }

        self.handler.resumed(&window);
        self.handler.resumed_shared(window.clone());
        self.window = Some(window);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        if window.id() != window_id {
            return;
        }

        match &event {
            WindowEvent::Resized(size) => {
                // A 0x0 size means the window is minimized: remember that
                // and suppress the specialized resize/redraw forwarding
                // until a real size returns.
                self.minimized = is_zero_size(*size);
                if !self.minimized {
                    self.handler.resized(window, *size);
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.handler.scale_factor_changed(window, *scale_factor);
            }
            WindowEvent::Focused(focused) => {
                self.handler.focused(*focused);
                if *focused {
                    window.set_cursor_visible(self.config.cursor_visible);
                    if let Some(mode) = self.config.cursor_grab {
                        if let Err(error) = window.set_cursor_grab(mode) {
                            warn!(%error, ?mode, "Could not capture the cursor on focus; will retry on the next focus");
                        }
                    }
                } else {
                    // Never leave a hidden or captured cursor active while the
                    // game is not the foreground application.
                    let _ = window.set_cursor_grab(CursorGrabMode::None);
                    window.set_cursor_visible(true);
                }
            }
            WindowEvent::RedrawRequested if !self.minimized => {
                self.handler.redraw_requested(window);
            }
            WindowEvent::Ime(ime) => {
                self.handler.ime_event(ime.into());
            }
            _ => {}
        }
        self.handler
            .window_event_with_loop(event_loop, window, &event);
        if matches!(event, WindowEvent::CloseRequested)
            && pacing::should_exit_on_close(self.handler.close_requested())
        {
            event_loop.exit();
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: DeviceEvent,
    ) {
        if self.window.is_some() {
            self.handler.device_event(&event);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(window) = self.window.as_ref() {
            self.handler.about_to_wait_with_loop(event_loop, window);
        }
        match pacing::decide_about_to_wait(self.handler.exit_requested(), self.next_redraw) {
            WaitDecision::Exit => event_loop.exit(),
            WaitDecision::WaitUntil(deadline) => {
                event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
            }
            WaitDecision::Wait => {}
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.handler.suspended();
        self.window = None;
        self.minimized = false;
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.handler.exiting();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_configuration_is_hd_ready_and_unconfined() {
        let config = WindowConfig::default();
        assert_eq!(config.width, 1280.0);
        assert_eq!(config.height, 720.0);
        assert!(config.cursor_visible);
        assert!(config.cursor_grab.is_none());
        assert!(config.fullscreen.is_none());
        assert_eq!(config.frame_interval, Some(Duration::from_millis(16)));
        assert!(config.validate().is_ok());
    }

    #[test]
    fn zero_size_is_detected_for_minimized_windows() {
        assert!(is_zero_size(PhysicalSize::new(0, 0)));
        assert!(is_zero_size(PhysicalSize::new(0, 720)));
        assert!(is_zero_size(PhysicalSize::new(1280, 0)));
        assert!(!is_zero_size(PhysicalSize::new(1280, 720)));
    }

    #[test]
    fn ime_hook_defaults_to_ignoring_events() {
        struct Recorder {
            seen: Vec<crate::PlatformImeEvent>,
        }
        impl PlatformEventHandler for Recorder {
            fn ime_event(&mut self, event: crate::PlatformImeEvent) {
                self.seen.push(event);
            }
        }
        struct Silent;
        impl PlatformEventHandler for Silent {}
        let mut silent = Silent;
        silent.ime_event(crate::PlatformImeEvent::Enabled); // must not panic

        let mut recorder = Recorder { seen: Vec::new() };
        recorder.ime_event(crate::PlatformImeEvent::Commit("x".to_owned()));
        assert_eq!(recorder.seen.len(), 1);
    }

    #[test]
    fn close_requested_defaults_to_exit_and_can_be_vetoed() {
        struct DefaultHandler;
        impl PlatformEventHandler for DefaultHandler {}
        struct VetoHandler;
        impl PlatformEventHandler for VetoHandler {
            fn close_requested(&mut self) -> bool {
                false
            }
        }
        assert!(DefaultHandler.close_requested());
        assert!(!VetoHandler.close_requested());
    }

    #[test]
    fn rejects_non_finite_or_non_positive_window_dimensions() {
        let mut config = WindowConfig {
            width: 0.0,
            ..WindowConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(PlatformError::InvalidWindowSize)
        ));
        config.width = f64::NAN;
        assert!(matches!(
            config.validate(),
            Err(PlatformError::InvalidWindowSize)
        ));
        config.width = 800.0;
        config.height = f64::INFINITY;
        assert!(matches!(
            config.validate(),
            Err(PlatformError::InvalidWindowSize)
        ));
    }

    #[test]
    fn rejects_zero_frame_interval_before_event_loop_creation() {
        let mut config = WindowConfig {
            frame_interval: Some(Duration::ZERO),
            ..WindowConfig::default()
        };
        assert!(matches!(
            config.validate(),
            Err(PlatformError::InvalidFrameInterval)
        ));
        config.frame_interval = None;
        assert!(config.validate().is_ok());
    }
}
