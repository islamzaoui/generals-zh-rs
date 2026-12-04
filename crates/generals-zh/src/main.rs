//! Standalone entry point for Command & Conquer: Generals – Zero Hour (Rust Port).

#![warn(missing_docs)]

use sage_vfs::{AssetDiscoveryOptions, VirtualFileSystem, discover_asset_locations};
use tracing::{error, info};

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    info!(
        "Starting generals-zh (1:1 port baseline: TheSuperHackers/GeneralsGameCode weekly-2026-11-27)"
    );

    let options = match AssetDiscoveryOptions::from_process_args() {
        Ok(options) => options,
        Err(error) => {
            error!(%error, "Invalid asset discovery command-line options");
            std::process::exit(2);
        }
    };
    let locations = match discover_asset_locations(options) {
        Ok(locations) => locations,
        Err(error) => {
            error!(%error, "Could not locate or validate Generals and Zero Hour assets");
            std::process::exit(1);
        }
    };

    let mut vfs = VirtualFileSystem::default();
    if let Err(error) = vfs.mount_asset_locations(&locations) {
        error!(%error, "Could not mount game assets");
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
    info!("Online multiplayer backend target: Steamworks; Network mode remains separate");
}
