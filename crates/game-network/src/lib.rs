//! Steamworks backend for the Online multiplayer experience.
//!
//! This crate owns Steam initialization, lobby discovery/invites, and Steam P2P transport.
//! The separate Network screen and its existing local/direct networking path are not replaced
//! or redirected through this crate.

#![warn(missing_docs)]

/// Networking errors.
#[derive(Debug, thiserror::Error)]
pub enum NetworkError {
    /// Steamworks SDK failed to initialize (e.g. Steam client not running).
    #[error("Steamworks initialization failed: {0}")]
    SteamInit(String),
}
