//! Lifecycle orchestration for engine subsystems.
//!
//! Ported from: Core/GameEngine/Include/Common/SubsystemInterface.h and
//! Core/GameEngine/Source/Common/System/SubsystemInterface.cpp.

use crate::CoreError;

/// Lifecycle contract for a SAGE engine subsystem.
pub trait Subsystem {
    /// Stable diagnostic name.
    fn name(&self) -> &'static str;
    /// Initializes resources and state.
    ///
    /// # Errors
    /// Returns an error when initialization fails.
    fn init(&mut self) -> Result<(), CoreError>;
    /// Runs after all registered subsystems have initialized.
    fn post_process_load(&mut self) {}
    /// Resets transient state for a new or loaded game.
    fn reset(&mut self);
    /// Services one engine update tick.
    fn update(&mut self) {}
    /// Draws subsystem-owned diagnostics or presentation.
    fn draw(&mut self) {}
    /// Releases resources. Implementations should not fail during shutdown.
    fn shutdown(&mut self) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ManagerState {
    Collecting,
    Ready,
    Failed,
    Stopped,
}

impl Default for ManagerState {
    fn default() -> Self {
        Self::Collecting
    }
}

/// Owns subsystems and enforces deterministic initialization/update/shutdown order.
///
/// Initialization, post-processing, update, and draw run in registration order.
/// Reset and shutdown run in reverse order, matching the original engine manager.
#[derive(Default)]
pub struct SubsystemManager {
    subsystems: Vec<Box<dyn Subsystem>>,
    initialized: usize,
    state: ManagerState,
}

impl SubsystemManager {
    /// Creates an empty manager.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a subsystem before initialization.
    ///
    /// # Errors
    /// Returns an error when registration is attempted after startup begins.
    pub fn register(&mut self, subsystem: Box<dyn Subsystem>) -> Result<(), CoreError> {
        if self.state != ManagerState::Collecting {
            return Err(CoreError::InvalidLifecycleState {
                operation: "register",
                state: self.state.name(),
            });
        }
        self.subsystems.push(subsystem);
        Ok(())
    }

    /// Initializes every subsystem, then invokes its post-load hook.
    ///
    /// If an initializer fails, previously initialized subsystems are shut down
    /// in reverse order and the manager enters the failed state.
    ///
    /// # Errors
    /// Returns the failing subsystem name and the original error description.
    pub fn initialize_all(&mut self) -> Result<(), CoreError> {
        if self.state != ManagerState::Collecting {
            return Err(CoreError::InvalidLifecycleState {
                operation: "initialize",
                state: self.state.name(),
            });
        }
        for index in 0..self.subsystems.len() {
            let name = self.subsystems[index].name();
            if let Err(error) = self.subsystems[index].init() {
                for subsystem in self.subsystems[..self.initialized].iter_mut().rev() {
                    subsystem.shutdown();
                }
                self.initialized = 0;
                self.state = ManagerState::Failed;
                return Err(CoreError::InitFailed {
                    subsystem: name,
                    reason: error.to_string(),
                });
            }
            self.initialized += 1;
        }
        for subsystem in &mut self.subsystems {
            subsystem.post_process_load();
        }
        self.state = ManagerState::Ready;
        Ok(())
    }

    /// Resets all initialized subsystems in reverse initialization order.
    ///
    /// # Errors
    /// Returns an error unless initialization completed successfully.
    pub fn reset_all(&mut self) -> Result<(), CoreError> {
        self.require_ready("reset")?;
        for subsystem in self.subsystems[..self.initialized].iter_mut().rev() {
            subsystem.reset();
        }
        Ok(())
    }

    /// Updates subsystems in registration order.
    pub fn update_all(&mut self) {
        if self.state == ManagerState::Ready {
            for subsystem in &mut self.subsystems[..self.initialized] {
                subsystem.update();
            }
        }
    }

    /// Draws subsystems in registration order.
    pub fn draw_all(&mut self) {
        if self.state == ManagerState::Ready {
            for subsystem in &mut self.subsystems[..self.initialized] {
                subsystem.draw();
            }
        }
    }

    /// Shuts down initialized subsystems in reverse order.
    pub fn shutdown_all(&mut self) {
        for subsystem in self.subsystems[..self.initialized].iter_mut().rev() {
            subsystem.shutdown();
        }
        self.initialized = 0;
        self.state = ManagerState::Stopped;
    }

    /// Returns whether all subsystems have initialized successfully.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.state == ManagerState::Ready
    }

    /// Returns the number of registered subsystems.
    #[must_use]
    pub fn len(&self) -> usize {
        self.subsystems.len()
    }

    /// Returns true when no subsystems are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.subsystems.is_empty()
    }

    fn require_ready(&self, operation: &'static str) -> Result<(), CoreError> {
        if self.state == ManagerState::Ready {
            Ok(())
        } else {
            Err(CoreError::InvalidLifecycleState {
                operation,
                state: self.state.name(),
            })
        }
    }
}

impl ManagerState {
    const fn name(self) -> &'static str {
        match self {
            Self::Collecting => "collecting",
            Self::Ready => "ready",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
        }
    }
}

impl Drop for SubsystemManager {
    fn drop(&mut self) {
        self.shutdown_all();
    }
}

#[cfg(test)]
mod tests {
    use super::{Subsystem, SubsystemManager};
    use crate::CoreError;
    use std::sync::{Arc, Mutex};

    struct TestSubsystem {
        name: &'static str,
        events: Arc<Mutex<Vec<String>>>,
        fail: bool,
    }
    impl Subsystem for TestSubsystem {
        fn name(&self) -> &'static str {
            self.name
        }
        fn init(&mut self) -> Result<(), CoreError> {
            self.events
                .lock()
                .unwrap()
                .push(format!("init:{}", self.name));
            if self.fail {
                return Err(CoreError::InitFailed {
                    subsystem: self.name,
                    reason: "fixture".into(),
                });
            }
            Ok(())
        }
        fn post_process_load(&mut self) {
            self.events
                .lock()
                .unwrap()
                .push(format!("post:{}", self.name));
        }
        fn reset(&mut self) {
            self.events
                .lock()
                .unwrap()
                .push(format!("reset:{}", self.name));
        }
        fn update(&mut self) {
            self.events
                .lock()
                .unwrap()
                .push(format!("update:{}", self.name));
        }
        fn draw(&mut self) {
            self.events
                .lock()
                .unwrap()
                .push(format!("draw:{}", self.name));
        }
        fn shutdown(&mut self) {
            self.events
                .lock()
                .unwrap()
                .push(format!("stop:{}", self.name));
        }
    }

    #[test]
    fn lifecycle_order_matches_the_engine_contract() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut manager = SubsystemManager::new();
        for name in ["audio", "render"] {
            manager
                .register(Box::new(TestSubsystem {
                    name,
                    events: Arc::clone(&events),
                    fail: false,
                }))
                .unwrap();
        }
        manager.initialize_all().unwrap();
        manager.update_all();
        manager.draw_all();
        manager.reset_all().unwrap();
        manager.shutdown_all();
        let actual = events.lock().unwrap().clone();
        let expected = [
            "init:audio",
            "init:render",
            "post:audio",
            "post:render",
            "update:audio",
            "update:render",
            "draw:audio",
            "draw:render",
            "reset:render",
            "reset:audio",
            "stop:render",
            "stop:audio",
        ]
        .map(str::to_owned);
        assert_eq!(actual, expected.to_vec());
    }

    #[test]
    fn failed_initialization_rolls_back_prior_subsystems() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut manager = SubsystemManager::new();
        manager
            .register(Box::new(TestSubsystem {
                name: "first",
                events: Arc::clone(&events),
                fail: false,
            }))
            .unwrap();
        manager
            .register(Box::new(TestSubsystem {
                name: "second",
                events: Arc::clone(&events),
                fail: true,
            }))
            .unwrap();
        assert!(manager.initialize_all().is_err());
        assert!(!manager.is_ready());
        let actual = events.lock().unwrap().clone();
        let expected = ["init:first", "init:second", "stop:first"].map(str::to_owned);
        assert_eq!(actual, expected.to_vec());
    }
}
