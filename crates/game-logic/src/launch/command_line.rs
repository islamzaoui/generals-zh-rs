//! Port of the upstream command line (`Core/GameEngine/Source/Common/CommandLine.cpp`).
//!
//! Upstream walks `argv` once, comparing each switch against a long chain of `-switch` names and
//! pulling the following token for the switches that take a value. This module keeps that shape
//! but reports the outcome as typed data: a [`CommandLineError`] for a malformed or unrecognised
//! switch instead of a silent warning, and a [`CommandLine`] whose fields are the switches this
//! port acts on.
//!
//! Only switches with a meaning in this port are accepted. The debug/CRC/benchmark switches of
//! the upstream chain (`-ClientDeepCRC`, `-NetCRCInterval`, `-forceBenchmark`, …) are not part of
//! the port yet, so passing them is an explicit error rather than a silent no-op.

use std::fmt;

/// A command-line parsing failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandLineError {
    /// A switch that takes a value was last on the line.
    MissingValue(String),
    /// A switch value could not be coerced to the expected type.
    InvalidValue {
        /// Switch name as written, without the leading dash.
        switch: String,
        /// The rejected value.
        value: String,
        /// Expected shape, e.g. `integer`.
        expected: &'static str,
    },
    /// The switch is not part of this port's command line.
    UnknownSwitch(String),
}

impl fmt::Display for CommandLineError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingValue(switch) => write!(formatter, "'-{switch}' requires a value"),
            Self::InvalidValue {
                switch,
                value,
                expected,
            } => write!(formatter, "'-{switch}' expects {expected}, got '{value}'"),
            Self::UnknownSwitch(switch) => write!(formatter, "unknown switch '-{switch}'"),
        }
    }
}

impl std::error::Error for CommandLineError {}

/// Startup switches understood by this port.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
// Each switch is an independent boolean flag in the upstream argument chain, so the struct
// mirrors that shape instead of packing them into one bitset.
#[allow(clippy::struct_excessive_bools)]
pub struct CommandLine {
    /// `-win` / `-fullscreen`; `-win` wins when both are present, as upstream.
    pub windowed: Option<bool>,
    /// `-xres`.
    pub x_resolution: Option<i32>,
    /// `-yres`.
    pub y_resolution: Option<i32>,
    /// `-fps`.
    pub fps_limit: Option<i32>,
    /// `-map`.
    pub map: Option<String>,
    /// `-mod`.
    pub mod_name: Option<String>,
    /// `-file`.
    pub file: Option<String>,
    /// `-setCwd`.
    pub working_directory: Option<String>,
    /// `-jobs`.
    pub jobs: Option<u32>,
    /// `-seed`.
    pub seed: Option<u32>,
    /// `-replay`.
    pub replay: Option<String>,
    /// `-loadreplay`.
    pub load_replay: Option<String>,
    /// `-loadsave`.
    pub load_save: Option<String>,
    /// `-headless`.
    pub headless: bool,
    /// `-noaudio`.
    pub no_audio: bool,
    /// `-nomusic`.
    pub no_music: bool,
    /// `-novideo`.
    pub no_video: bool,
    /// `-noshaders`.
    pub no_shaders: bool,
    /// `-noshellmap`.
    pub no_shell_map: bool,
    /// `-shellmap`.
    pub shell_map: bool,
    /// `-nologo`.
    pub no_logo: bool,
    /// `-nocinematic`.
    pub no_cinematic: bool,
    /// `-lowDetail`.
    pub low_detail: bool,
    /// `-noFPSLimit`.
    pub no_fps_limit: bool,
    /// `-noDynamicLOD`.
    pub no_dynamic_lod: bool,
    /// `-useCwd`.
    pub use_current_working_directory: bool,
}

impl CommandLine {
    /// Parses a full argument vector, skipping `argv[0]`.
    ///
    /// # Errors
    ///
    /// Returns a [`CommandLineError`] for an unknown switch, a missing switch value, or a value
    /// that does not match the switch's type.
    pub fn from_args<I, S>(args: I) -> Result<Self, CommandLineError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut command_line = Self::default();
        command_line.apply(args)?;
        Ok(command_line)
    }

    /// Parses a switch list that does not include `argv[0]`.
    ///
    /// # Errors
    ///
    /// Returns a [`CommandLineError`] for an unknown switch, a missing switch value, or a value
    /// that does not match the switch's type.
    pub fn parse<I, S>(args: I) -> Result<Self, CommandLineError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self::from_args(args)
    }

    /// Applies a switch list that does not include `argv[0]` to this value.
    ///
    /// # Errors
    ///
    /// Returns a [`CommandLineError`] for an unknown switch, a missing switch value, or a value
    /// that does not match the switch's type.
    pub fn apply<I, S>(&mut self, args: I) -> Result<(), CommandLineError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut arguments = args.into_iter().map(|arg| arg.as_ref().to_owned());
        while let Some(argument) = arguments.next() {
            let name = switch_name(&argument);
            if name.is_empty() {
                continue;
            }
            let mut value = || -> Result<String, CommandLineError> {
                arguments
                    .next()
                    .ok_or_else(|| CommandLineError::MissingValue(name.clone()))
            };
            match name.as_str() {
                "win" => self.windowed = Some(true),
                "fullscreen" => {
                    if self.windowed != Some(true) {
                        self.windowed = Some(false);
                    }
                }
                "xres" => self.x_resolution = Some(integer(&name, &value()?)?),
                "yres" => self.y_resolution = Some(integer(&name, &value()?)?),
                "fps" => self.fps_limit = Some(integer(&name, &value()?)?),
                "map" => self.map = Some(value()?),
                "mod" => self.mod_name = Some(value()?),
                "file" => self.file = Some(value()?),
                "setCwd" | "setcwd" => self.working_directory = Some(value()?),
                "jobs" => self.jobs = Some(unsigned(&name, &value()?)?),
                "seed" => self.seed = Some(unsigned(&name, &value()?)?),
                "replay" => self.replay = Some(value()?),
                "loadreplay" => self.load_replay = Some(value()?),
                "loadsave" => self.load_save = Some(value()?),
                "headless" => self.headless = true,
                "noaudio" => self.no_audio = true,
                "nomusic" => self.no_music = true,
                "novideo" => self.no_video = true,
                "noshaders" => self.no_shaders = true,
                "noshellmap" => self.no_shell_map = true,
                "shellmap" => self.shell_map = true,
                "nologo" => self.no_logo = true,
                "nocinematic" => self.no_cinematic = true,
                "lowDetail" | "lowdetail" => self.low_detail = true,
                "noFPSLimit" | "nofpslimit" => self.no_fps_limit = true,
                "noDynamicLOD" | "nodynamiclod" => self.no_dynamic_lod = true,
                "useCwd" | "usecwd" => self.use_current_working_directory = true,
                other => return Err(CommandLineError::UnknownSwitch(other.to_owned())),
            }
        }
        Ok(())
    }

    /// Whether the audio mixer should start; `-noaudio` disables it.
    #[must_use]
    pub fn audio_enabled(&self) -> bool {
        !self.no_audio
    }

    /// Whether the video player should start; `-novideo` disables it.
    #[must_use]
    pub fn video_enabled(&self) -> bool {
        !self.no_video
    }

    /// Whether a window and event loop should be created at all.
    #[must_use]
    pub fn interactive(&self) -> bool {
        !self.headless
    }
}

fn switch_name(argument: &str) -> String {
    argument.trim_start_matches('-').to_owned()
}

fn integer(switch: &str, value: &str) -> Result<i32, CommandLineError> {
    value
        .parse::<i32>()
        .map_err(|_| CommandLineError::InvalidValue {
            switch: switch.to_owned(),
            value: value.to_owned(),
            expected: "an integer",
        })
}

fn unsigned(switch: &str, value: &str) -> Result<u32, CommandLineError> {
    value
        .parse::<u32>()
        .map_err(|_| CommandLineError::InvalidValue {
            switch: switch.to_owned(),
            value: value.to_owned(),
            expected: "a non-negative integer",
        })
}
