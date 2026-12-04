//! `GeneralsMD` client presentation: `Drawable`, `ParticleSystem`, `FXList`, `InGameUI`,
//! `ControlBar`, and menu callbacks.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

/// High-level menu screen states (note: legacy `GameSpy` `Online` screen is removed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuScreen {
    /// Main menu (`MainMenu.wnd`).
    Main,
    /// Unified Steamworks Network lobby screen (replaces both Online and IP-only LAN).
    Network,
    /// Skirmish setup screen.
    Skirmish,
    /// Replay browser.
    Replay,
    /// Options screen.
    Options,
}
