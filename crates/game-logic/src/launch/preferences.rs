//! `Options.ini` and `MyPreferences.ini` access.
//!
//! Ported from: `Core/GameEngine/Source/Common/OptionPreferences.cpp` and
//! `Core/GameEngine/Source/Common/UserPreferences.cpp`.
//!
//! Both upstream files read a plain `[Section]` / `Key = Value` file through `INI::getString`,
//! `getInt`, `getReal`, and `getBool`, then clamp the interesting keys. `sage-ini` parses block
//! styles (`Block Name … End`), not `[Section]` files, so this module carries the small
//! section reader the preference files need and exposes typed, clamped accessors for the keys the
//! upstream accessors use.

use std::collections::BTreeMap;
use std::fmt;

/// A preference file parsing failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreferencesError {
    /// A `[Section]` header had no closing bracket.
    MalformedSection {
        /// 1-based source line.
        line: usize,
        /// The offending line.
        text: String,
    },
    /// A field was written outside of any section.
    FieldOutsideSection {
        /// 1-based source line.
        line: usize,
        /// The offending line.
        text: String,
    },
    /// The file appeared after an `[Include]`-style line and an include cycle was detected.
    IncludeCycle(String),
}

impl fmt::Display for PreferencesError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedSection { line, text } => {
                write!(
                    formatter,
                    "malformed section header at line {line}: '{text}'"
                )
            }
            Self::FieldOutsideSection { line, text } => {
                write!(
                    formatter,
                    "field outside a section at line {line}: '{text}'"
                )
            }
            Self::IncludeCycle(file) => write!(formatter, "include cycle through '{file}'"),
        }
    }
}

impl std::error::Error for PreferencesError {}

/// One `Key = Value` line of a preference file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreferenceField {
    /// Key as written (case preserved; lookups are case-insensitive).
    pub key: String,
    /// Value as written, trimmed.
    pub value: String,
    /// 1-based source line.
    pub line: usize,
}

/// A parsed `[Section]`-style preference file, preserving section and field order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PreferenceFile {
    sections: BTreeMap<String, Vec<PreferenceField>>,
}

impl PreferenceFile {
    /// Parses a preference file.
    ///
    /// # Errors
    ///
    /// Returns [`PreferencesError`] for a malformed section header or a field that appears before
    /// the first section.
    pub fn parse(source: &str) -> Result<Self, PreferencesError> {
        let mut file = Self::default();
        let mut current: Option<String> = None;
        for (index, raw) in source.lines().enumerate() {
            let line_number = index + 1;
            let line = raw.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with("//") {
                continue;
            }
            if let Some(header) = line.strip_prefix('[') {
                let Some(name) = header.strip_suffix(']') else {
                    return Err(PreferencesError::MalformedSection {
                        line: line_number,
                        text: line.to_owned(),
                    });
                };
                let name = name.trim().to_owned();
                file.sections.entry(name.clone()).or_default();
                current = Some(name);
                continue;
            }
            let Some(section) = current.as_ref() else {
                return Err(PreferencesError::FieldOutsideSection {
                    line: line_number,
                    text: line.to_owned(),
                });
            };
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            file.sections
                .entry(section.clone())
                .or_default()
                .push(PreferenceField {
                    key: key.trim().to_owned(),
                    value: value.trim().trim_matches('"').to_owned(),
                    line: line_number,
                });
        }
        Ok(file)
    }

    /// Looks a key up in one section, case-insensitively.
    #[must_use]
    pub fn get(&self, section: &str, key: &str) -> Option<&PreferenceField> {
        let section = self
            .sections
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(section))?
            .1;
        section
            .iter()
            .find(|field| field.key.eq_ignore_ascii_case(key))
    }

    /// Returns the section names in file order.
    #[must_use]
    pub fn sections(&self) -> Vec<&str> {
        self.sections.keys().map(String::as_str).collect()
    }
}

/// Typed accessors shared by [`OptionPreferences`] and [`UserPreferences`].
fn value<'a>(file: &'a PreferenceFile, section: &str, key: &str) -> Option<&'a str> {
    file.get(section, key).map(|field| field.value.as_str())
}

fn as_integer(file: &PreferenceFile, section: &str, key: &str) -> Option<i32> {
    value(file, section, key)?.parse::<i32>().ok()
}

fn as_real(file: &PreferenceFile, section: &str, key: &str) -> Option<f32> {
    value(file, section, key)?.parse::<f32>().ok()
}

/// Upstream `getBoolFromString`: `yes`/`true`/`1` are true, `no`/`false`/`0` are false.
#[must_use]
pub fn parse_preference_bool(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "yes" | "true" | "1" | "on" => Some(true),
        "no" | "false" | "0" | "off" => Some(false),
        _ => None,
    }
}

fn as_bool(file: &PreferenceFile, section: &str, key: &str) -> Option<bool> {
    parse_preference_bool(value(file, section, key)?)
}

/// `[Options]` section of `Options.ini`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OptionPreferences {
    /// The parsed file.
    pub file: PreferenceFile,
}

impl OptionPreferences {
    /// Wraps a parsed file.
    #[must_use]
    pub fn new(file: PreferenceFile) -> Self {
        Self { file }
    }

    /// Parses `Options.ini` text.
    ///
    /// # Errors
    ///
    /// Returns [`PreferencesError`] when the file is malformed.
    pub fn parse(source: &str) -> Result<Self, PreferencesError> {
        Ok(Self::new(PreferenceFile::parse(source)?))
    }

    fn option(&self, key: &str) -> Option<&str> {
        value(&self.file, "Options", key)
    }

    /// `Resolution`, as `WIDTHxHEIGHT`.
    #[must_use]
    pub fn resolution(&self) -> Option<crate::launch::global_data::Resolution> {
        crate::launch::global_data::parse_resolution(self.option("Resolution")?).ok()
    }

    /// `MusicVolume`, clamped to `0.0..=1.0`.
    #[must_use]
    pub fn music_volume(&self) -> Option<f32> {
        as_real(&self.file, "Options", "MusicVolume").map(|volume| volume.clamp(0.0, 1.0))
    }

    /// `SFXVolume`, clamped to `0.0..=1.0`.
    #[must_use]
    pub fn sound_volume(&self) -> Option<f32> {
        as_real(&self.file, "Options", "SFXVolume").map(|volume| volume.clamp(0.0, 1.0))
    }

    /// `VoiceVolume`, clamped to `0.0..=1.0`.
    #[must_use]
    pub fn voice_volume(&self) -> Option<f32> {
        as_real(&self.file, "Options", "VoiceVolume").map(|volume| volume.clamp(0.0, 1.0))
    }

    /// `Gamma`, clamped to `0.6..=2.0` (`0.0` in the file means "unset").
    #[must_use]
    pub fn gamma(&self) -> Option<f32> {
        let gamma = as_real(&self.file, "Options", "Gamma")?;
        (gamma > 0.0).then(|| gamma.clamp(0.6, 2.0))
    }

    /// `StaticGameLOD` class name.
    #[must_use]
    pub fn static_lod(&self) -> Option<&str> {
        self.option("StaticGameLOD")
    }

    /// `TextureReduction`, clamped to `0..=8`.
    #[must_use]
    pub fn texture_reduction(&self) -> Option<i32> {
        as_integer(&self.file, "Options", "TextureReduction").map(|level| level.clamp(0, 8))
    }

    /// `FPSLimit`.
    #[must_use]
    pub fn fps_limit(&self) -> Option<i32> {
        as_integer(&self.file, "Options", "FPSLimit").map(|limit| limit.clamp(0, 1000))
    }

    /// `AntiAliasing` level.
    #[must_use]
    pub fn anti_aliasing(&self) -> Option<i32> {
        as_integer(&self.file, "Options", "AntiAliasing").map(|level| level.clamp(0, 8))
    }

    /// `UseAlternateMouse`.
    #[must_use]
    pub fn use_alternate_mouse(&self) -> Option<bool> {
        as_bool(&self.file, "Options", "UseAlternateMouse")
    }

    /// `PlayerObserverEnabled`.
    #[must_use]
    pub fn observers_enabled(&self) -> Option<bool> {
        as_bool(&self.file, "Options", "PlayerObserverEnabled")
    }

    /// `CampaignDifficulty`.
    #[must_use]
    pub fn campaign_difficulty(&self) -> Option<&str> {
        self.option("CampaignDifficulty")
    }
}

/// `[User Preferences]` section of the user's preference file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UserPreferences {
    /// The parsed file.
    pub file: PreferenceFile,
}

/// Section name the upstream user preferences live in.
pub const USER_PREFERENCES_SECTION: &str = "User Preferences";

impl UserPreferences {
    /// Wraps a parsed file.
    #[must_use]
    pub fn new(file: PreferenceFile) -> Self {
        Self { file }
    }

    /// Parses preference text.
    ///
    /// # Errors
    ///
    /// Returns [`PreferencesError`] when the file is malformed.
    pub fn parse(source: &str) -> Result<Self, PreferencesError> {
        Ok(Self::new(PreferenceFile::parse(source)?))
    }

    fn preference(&self, key: &str) -> Option<&str> {
        value(&self.file, USER_PREFERENCES_SECTION, key)
    }

    /// `Side`, the preferred faction.
    #[must_use]
    pub fn side(&self) -> Option<&str> {
        self.preference("Side")
    }

    /// `Color`, the preferred player colour index.
    #[must_use]
    pub fn color(&self) -> Option<i32> {
        as_integer(&self.file, USER_PREFERENCES_SECTION, "Color").map(|color| color.clamp(0, 7))
    }

    /// `StartingCash`.
    #[must_use]
    pub fn starting_cash(&self) -> Option<i32> {
        as_integer(&self.file, USER_PREFERENCES_SECTION, "StartingCash").map(|cash| cash.max(0))
    }

    /// `Map`, the last played map.
    #[must_use]
    pub fn map(&self) -> Option<&str> {
        self.preference("Map")
    }

    /// `NumPlayers`, clamped to the supported skirmish range `2..=8`.
    #[must_use]
    pub fn player_count(&self) -> Option<i32> {
        as_integer(&self.file, USER_PREFERENCES_SECTION, "NumPlayers")
            .map(|count| count.clamp(2, 8))
    }

    /// `AllowObservers`.
    #[must_use]
    pub fn allow_observers(&self) -> Option<bool> {
        as_bool(&self.file, USER_PREFERENCES_SECTION, "AllowObservers")
    }

    /// `SuperweaponRestrict`, the maximum number of superweapons per player.
    #[must_use]
    pub fn superweapon_restrict(&self) -> Option<i32> {
        as_integer(&self.file, USER_PREFERENCES_SECTION, "SuperweaponRestrict")
            .map(|count| count.clamp(0, 10))
    }

    /// `MaxDisconnects`.
    #[must_use]
    pub fn max_disconnects(&self) -> Option<i32> {
        as_integer(&self.file, USER_PREFERENCES_SECTION, "MaxDisconnects").map(|count| count.max(0))
    }

    /// `WaitTime`, in seconds.
    #[must_use]
    pub fn wait_time(&self) -> Option<i32> {
        as_integer(&self.file, USER_PREFERENCES_SECTION, "WaitTime").map(|time| time.max(0))
    }

    /// `UseSystemMapDir`, whether the system map directory is used.
    #[must_use]
    pub fn use_system_map_dir(&self) -> Option<bool> {
        as_bool(&self.file, USER_PREFERENCES_SECTION, "UseSystemMapDir")
    }
}
