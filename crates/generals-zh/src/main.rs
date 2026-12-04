//! Standalone entry point for **Command & Conquer: Generals – Zero Hour (Rust Port)**.

#![warn(missing_docs)]

use anyhow::Result;
use tracing::info;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    info!(
        "Starting generals-zh (1:1 port baseline: TheSuperHackers/GeneralsGameCode weekly-2026-11-27)"
    );
    info!("Mods directory: ./mods");
    info!("Multiplayer backend: Steamworks SDK (Direct-to-Network)");

    Ok(())
}
