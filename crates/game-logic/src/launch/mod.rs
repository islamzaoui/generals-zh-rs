//! Launch configuration: global data, the command line, and the user's preferences.
//!
//! The upstream game builds one writable `GlobalData` at startup from four sources, in this
//! order: the `GameData` INI block, the command line, `Options.ini`, and the user preference
//! file. This module ports the pieces the port can act on today:
//!
//! * [`global_data`] — the `GameData` field table and the resolution/override merge.
//! * [`command_line`] — the switches this port acts on, with typed errors.
//! * [`preferences`] — `[Section]`-style `Options.ini`/user-preference access with upstream clamps.
//!
//! The renderer, audio mixer, and video player that consume these values arrive in Phases 2 and
//! 3; [`GlobalData`] is the single struct they read from.

pub mod command_line;
pub mod global_data;
pub mod preferences;
#[cfg(test)]
mod tests;

pub use command_line::{CommandLine, CommandLineError};
pub use global_data::{GameData, GlobalData, LaunchOverrides, Resolution, parse_resolution};
pub use preferences::{
    OptionPreferences, PreferenceFile, PreferencesError, USER_PREFERENCES_SECTION, UserPreferences,
};
