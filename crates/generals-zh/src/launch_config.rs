//! Launch configuration resolution: command line, `Options.ini`, and `GameData` defaults.
//!
//! Ported from: `GeneralsMD/Code/Main/WinMain.cpp` (`main`'s command-line handling) and
//! `GeneralsMD/Code/GameEngine/Source/Common/GlobalData.cpp` (`GlobalData::init` reading
//! `g_globalData`, then the command line overrides).
//!
//! The launcher resolves the three layers once, before the window exists, and hands the result to
//! the window configuration and to the media subsystems.

use std::env;

use game_logic::launch::{CommandLine, GameData, GlobalData, LaunchOverrides, OptionPreferences};
use tracing::{error, info, warn};

/// Resolves the command line, `Options.ini`, and the `GameData` defaults into launch state.
#[must_use]
pub fn configure_launch() -> (CommandLine, GlobalData, Option<OptionPreferences>) {
    let command_line = match CommandLine::from_args(env::args().skip(1)) {
        Ok(command_line) => command_line,
        Err(failure) => {
            error!(%failure, "Invalid command line");
            std::process::exit(2);
        }
    };
    if let Some(directory) = command_line.working_directory.as_deref() {
        if let Err(failure) = env::set_current_dir(directory) {
            error!(%failure, %directory, "Could not change working directory");
            std::process::exit(2);
        }
    }

    // `Options.ini` supplies the player's saved video settings; the command line still wins.
    let preferences = std::fs::read_to_string("Options.ini")
        .ok()
        .and_then(|text| match OptionPreferences::parse(&text) {
            Ok(preferences) => Some(preferences),
            Err(failure) => {
                warn!(%failure, "Ignoring malformed Options.ini");
                None
            }
        });
    let mut game_data = GameData::default();
    if let Some(resolution) = preferences.as_ref().and_then(OptionPreferences::resolution) {
        game_data.x_resolution = resolution.width;
        game_data.y_resolution = resolution.height;
        game_data.windowed = true;
    }
    if let Some(limit) = preferences.as_ref().and_then(OptionPreferences::fps_limit) {
        game_data.frames_per_second_limit = limit;
        game_data.use_fps_limit = limit > 0;
    }
    let global_data =
        GlobalData::resolve(game_data, LaunchOverrides::from_command_line(&command_line));
    let resolution = global_data.resolution();
    info!(
        width = resolution.width,
        height = resolution.height,
        windowed = global_data.windowed(),
        frame_rate_limit = ?global_data.frame_rate_limit(),
        map = ?global_data.initial_map(),
        mod_name = ?global_data.mod_name(),
        "Launch configuration resolved"
    );
    (command_line, global_data, preferences)
}
