//! Steamworks SDK multiplayer transport & lobby matchmaking for `generals-zh-rs`.
//!
//! Replaces legacy `GameSpy` (`Online`) and IP-only LAN with Steam Lobbies and
//! `NetworkingSockets` P2P transport while preserving Zero Hour lockstep `FrameData` sync.

#![warn(missing_docs)]

/// Networking errors.
#[derive(Debug, thiserror::Error)]
pub enum NetworkError {
    /// Steamworks SDK failed to initialize (e.g. Steam client not running).
    #[error("Steamworks initialization failed: {0}")]
    SteamInit(String),
}
