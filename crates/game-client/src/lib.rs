//! `GeneralsMD` client presentation: `Drawable`, `ParticleSystem`, `FXList`, `InGameUI`,
//! `ControlBar`, and menu callbacks.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

/// High-level menu screen states.
///
/// Online and Network are intentionally separate destinations: Online is the Steam-powered
/// internet multiplayer experience; Network preserves the existing local/direct network flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuScreen {
    /// Main menu (`MainMenu.wnd`).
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
