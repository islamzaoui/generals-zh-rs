//! `SpecialPower` blocks from `SpecialPower.ini`.
//!
//! Ported from: `GeneralsMD/Code/GameEngine/Source/Common/RTS/SpecialPower.cpp`
//! (`SpecialPowerTemplate::m_specialPowerFieldParse`).

crate::ini_block! {
    /// One special-power definition.
    pub struct SpecialPowerTemplate : "SpecialPower" {
        /// Recharge time in milliseconds (`INI::parseDurationUnsignedInt` converts to frames).
        "ReloadTime" => reload_time_frames: u32, duration = 0u32;
        /// Science the player must own before the power is available.
        "RequiredScience" => required_science: Option<String>, optional_text = None;
        /// Sound played when the power is triggered on a target.
        "InitiateSound" => initiate_sound: String, text = String::new();
        /// Sound played when the power is triggered at a location.
        "InitiateAtLocationSound" => initiate_at_location_sound: String, text = String::new();
        /// Whether the recharge timer is shown to every player.
        "PublicTimer" => public_timer: bool, boolean = false;
        /// `SpecialPowerType` index (`SpecialPowerMaskType::getBitNames`).
        "Enum" => power_type: String, text = String::new();
        /// Detection window in milliseconds.
        "DetectionTime" => detection_time_frames: u32, duration = 0u32;
        /// Whether the timer is shared between players in sync.
        "SharedSyncedTimer" => shared_synced_timer: bool, boolean = false;
        /// How long the target stays visible after use, in milliseconds.
        "ViewObjectDuration" => view_object_duration_frames: u32, duration = 0u32;
        /// Range within which the target stays visible.
        "ViewObjectRange" => view_object_range: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Radius of the radius-cursor ring.
        "RadiusCursorRadius" => radius_cursor_radius: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Whether the power appears on the shortcut bar.
        "ShortcutPower" => shortcut_power: bool, boolean = false;
        /// Academy classification, an `AcademyClassificationType` index.
        "AcademyClassify" => academy_classification: String, text = String::new();
    }
}

impl SpecialPowerTemplate {
    /// Returns the reload time in logic frames (`ReloadTime` converted by the field table).
    #[must_use]
    pub const fn reload_frames(&self) -> u32 {
        self.reload_time_frames
    }
}
