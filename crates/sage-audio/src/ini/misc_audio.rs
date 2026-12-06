//! `MiscAudio` block: named sound-event references for UI, radar, crates, and sabotage cues.
//!
//! Ported from: `Core/GameEngine/Source/Common/INI/INIMiscAudio.cpp`
//! (`MiscAudio::m_fieldParseTable`, `INI::parseMiscAudio`). Every row is an `AudioEventRTS` in
//! upstream, which this port keeps as the event name; the event store resolves it at play time.

sage_ini::ini_block! {
    /// The `MiscAudio` block (one per install).
    pub struct MiscAudio : "MiscAudio" {
        /// Radar unit-under-attack cue (`RadarNotifyUnitUnderAttackSound`).
        "RadarNotifyUnitUnderAttackSound" => radar_unit_under_attack: String, text = String::new();
        /// Radar harvester-under-attack cue (`RadarNotifyHarvesterUnderAttackSound`).
        "RadarNotifyHarvesterUnderAttackSound" => radar_harvester_under_attack: String, text = String::new();
        /// Radar structure-under-attack cue (`RadarNotifyStructureUnderAttackSound`).
        "RadarNotifyStructureUnderAttackSound" => radar_structure_under_attack: String, text = String::new();
        /// Radar under-attack cue (`RadarNotifyUnderAttackSound`).
        "RadarNotifyUnderAttackSound" => radar_under_attack: String, text = String::new();
        /// Radar infiltration cue (`RadarNotifyInfiltrationSound`).
        "RadarNotifyInfiltrationSound" => radar_infiltration: String, text = String::new();
        /// Radar online cue (`RadarNotifyOnlineSound`).
        "RadarNotifyOnlineSound" => radar_online: String, text = String::new();
        /// Radar offline cue (`RadarNotifyOfflineSound`).
        "RadarNotifyOfflineSound" => radar_offline: String, text = String::new();
        /// Defector timer tick (`DefectorTimerTickSound`).
        "DefectorTimerTickSound" => defector_timer_tick: String, text = String::new();
        /// Defector timer ding (`DefectorTimerDingSound`).
        "DefectorTimerDingSound" => defector_timer_ding: String, text = String::new();
        /// Lock-on tick (`LockonTickSound`).
        "LockonTickSound" => lockon_tick: String, text = String::new();
        /// All-cheer cue (`AllCheerSound`).
        "AllCheerSound" => all_cheer: String, text = String::new();
        /// Battle-cry cue (`BattleCrySound`).
        "BattleCrySound" => battle_cry: String, text = String::new();
        /// GUI click (`GUIClickSound`).
        "GUIClickSound" => gui_click: String, text = String::new();
        /// Invalid-command cue (`NoCanDoSound`).
        "NoCanDoSound" => no_can_do: String, text = String::new();
        /// Stealth discovered cue (`StealthDiscoveredSound`).
        "StealthDiscoveredSound" => stealth_discovered: String, text = String::new();
        /// Stealth neutralized cue (`StealthNeutralizedSound`).
        "StealthNeutralizedSound" => stealth_neutralized: String, text = String::new();
        /// Money deposit cue (`MoneyDepositSound`).
        "MoneyDepositSound" => money_deposit: String, text = String::new();
        /// Money withdraw cue (`MoneyWithdrawSound`).
        "MoneyWithdrawSound" => money_withdraw: String, text = String::new();
        /// Building disabled cue (`BuildingDisabled`).
        "BuildingDisabled" => building_disabled: String, text = String::new();
        /// Building re-enabled cue (`BuildingReenabled`).
        "BuildingReenabled" => building_reenabled: String, text = String::new();
        /// Vehicle disabled cue (`VehicleDisabled`).
        "VehicleDisabled" => vehicle_disabled: String, text = String::new();
        /// Vehicle re-enabled cue (`VehicleReenabled`).
        "VehicleReenabled" => vehicle_reenabled: String, text = String::new();
        /// Splatter of a vehicle's pilot brain (`SplatterVehiclePilotsBrain`).
        "SplatterVehiclePilotsBrain" => splatter_pilot_brain: String, text = String::new();
        /// Terrorist-in-car move voice (`TerroristInCarMoveVoice`).
        "TerroristInCarMoveVoice" => terrorist_move_voice: String, text = String::new();
        /// Terrorist-in-car attack voice (`TerroristInCarAttackVoice`).
        "TerroristInCarAttackVoice" => terrorist_attack_voice: String, text = String::new();
        /// Terrorist-in-car select voice (`TerroristInCarSelectVoice`).
        "TerroristInCarSelectVoice" => terrorist_select_voice: String, text = String::new();
        /// Heal crate pickup (`CrateHeal`).
        "CrateHeal" => crate_heal: String, text = String::new();
        /// Shroud crate pickup (`CrateShroud`).
        "CrateShroud" => crate_shroud: String, text = String::new();
        /// Salvage crate pickup (`CrateSalvage`).
        "CrateSalvage" => crate_salvage: String, text = String::new();
        /// Free-unit crate pickup (`CrateFreeUnit`).
        "CrateFreeUnit" => crate_free_unit: String, text = String::new();
        /// Money crate pickup (`CrateMoney`).
        "CrateMoney" => crate_money: String, text = String::new();
        /// Unit promotion cue (`UnitPromoted`).
        "UnitPromoted" => unit_promoted: String, text = String::new();
        /// Repair sparks (`RepairSparks`).
        "RepairSparks" => repair_sparks: String, text = String::new();
        /// Sabotage shut-down of a building (`SabotageShutDownBuilding`).
        "SabotageShutDownBuilding" => sabotage_shut_down: String, text = String::new();
        /// Sabotage timer reset of a building (`SabotageResetTimeBuilding`).
        "SabotageResetTimeBuilding" => sabotage_reset_timer: String, text = String::new();
        /// Aircraft wheel screech (`AircraftWheelScreech`).
        "AircraftWheelScreech" => aircraft_wheel_screech: String, text = String::new();
    }
}
