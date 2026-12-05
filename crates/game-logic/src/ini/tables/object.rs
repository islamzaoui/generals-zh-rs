//! `Object` blocks from `Object/*.ini`, the `ThingTemplate` table.
//!
//! Ported from: `Core/GameEngine/Source/Common/Thing/ThingTemplate.cpp`
//! (`ThingTemplate::s_objectFieldParseTable`).
//!
//! Scope: the scalar and name-list rows of the table. The sub-block rows (`ArmorSet`, `WeaponSet`,
//! `Behavior`, `Body`, `Draw`, `ClientUpdate`, `CommandSet`, `Geometry`, `Shadow`,
//! `UnitSpecificSounds`, `UnitSpecificFX`, …) open their own `FieldParse` tables over module
//! objects, so they land with the `ThingTemplate`/`Module` port in Phase 4.4. Until then a block
//! that uses them reports them as unknown fields, which keeps the gap diagnosable instead of silent.

crate::ini_block! {
    /// One object template.
    pub struct ThingTemplate : "Object" {
        /// Localized display label.
        "DisplayName" => display_name: String, text = String::new();
        /// Radar priority class (`RadarPriorityType` index).
        "RadarPriority" => radar_priority: String, text = String::new();
        /// Slots this object occupies in a transport.
        "TransportSlotCount" => transport_slot_count: i32, integer(0, 100) = 0;
        /// Width of a fence-style footprint.
        "FenceWidth" => fence_width: f32, decimal(0.0, 1000.0) = 0.0;
        /// X offset of a fence-style footprint.
        "FenceXOffset" => fence_x_offset: f32, decimal(-1000.0, 1000.0) = 0.0;
        /// Whether the object is a bridge.
        "IsBridge" => is_bridge: bool, boolean = false;
        /// Vision radius.
        "VisionRange" => vision_range: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Radius this object clears shroud in.
        "ShroudClearingRange" => shroud_clearing_range: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Radius this object reveals to every player.
        "ShroudRevealToAllRange" => shroud_reveal_to_all_range: f32, decimal(0.0, 100_000.0) = 0.0;
        /// View angle used when the object is placed in the map editor, in degrees.
        "PlacementViewAngle" => placement_view_angle: f32, angle = 0.0;
        /// Exit width of a factory.
        "FactoryExitWidth" => factory_exit_width: f32, decimal(0.0, 1000.0) = 0.0;
        /// Extra bib width added to a factory exit.
        "FactoryExtraBibWidth" => factory_extra_bib_width: f32, decimal(0.0, 1000.0) = 0.0;
        /// Skill points awarded for killing this object.
        "SkillPointValue" => skill_point_value: i32, integer(0, 100_000) = 0;
        /// Experience awarded for killing this object.
        "ExperienceValue" => experience_value: i32, integer(0, 100_000) = 0;
        /// Experience needed before this object gains veterancy.
        "ExperienceRequired" => experience_required: i32, integer(0, 1_000_000) = 0;
        /// Whether the object can gain veterancy.
        "IsTrainable" => is_trainable: bool, boolean = false;
        /// Guard behavior when entering a structure.
        "EnterGuard" => enter_guard: String, text = String::new();
        /// Guard behavior when hijacking a structure.
        "HijackGuard" => hijack_guard: String, text = String::new();
        /// Side this object belongs to.
        "Side" => side: String, text = String::new();
        /// Sciences required before the object can be built.
        "Prerequisites" => prerequisites: Vec<String>, names = Vec::new();
        /// Whether the object appears in the build queue.
        "Buildable" => buildable: bool, boolean = false;
        /// Build cost.
        "BuildCost" => build_cost: i32, integer(0, 1_000_000) = 0;
        /// Build time in seconds.
        "BuildTime" => build_time: f32, decimal(0.0, 3600.0) = 0.0;
        /// Refund percentage paid when the object is sold.
        "RefundValue" => refund_value: f32, decimal(0.0, 100.0) = 0.0;
        /// Sound played when construction completes.
        "BuildCompletion" => build_completion: String, text = String::new();
        /// Power produced by this object.
        "EnergyProduction" => energy_production: i32, integer(0, 100_000) = 0;
        /// Power consumed by this object.
        "EnergyBonus" => energy_bonus: i32, integer(0, 100_000) = 0;
        /// Whether the object is hidden from the player.
        "IsForbidden" => is_forbidden: bool, boolean = false;
        /// Whether the object is shown as a prerequisite.
        "IsPrerequisite" => is_prerequisite: bool, boolean = false;
        /// UI display color.
        "DisplayColor" => display_color: [u8; 4], rgba = [255u8, 255, 255, 255];
        /// Editor sorting class.
        "EditorSorting" => editor_sorting: String, text = String::new();
        /// Kind-of flags (`KINDOF_*` names).
        "KindOf" => kind_of: Vec<String>, names = Vec::new();
        /// Uniform model scale.
        "Scale" => scale: f32, decimal(0.0, 1000.0) = 1.0;
        /// Major radius of the object footprint.
        "GeometryMajorRadius" => geometry_major_radius: f32, decimal(0.0, 10_000.0) = 0.0;
        /// Minor radius of the object footprint.
        "GeometryMinorRadius" => geometry_minor_radius: f32, decimal(0.0, 10_000.0) = 0.0;
        /// Height of the object footprint.
        "GeometryHeight" => geometry_height: f32, decimal(0.0, 10_000.0) = 0.0;
        /// Whether the footprint is "small" for collision purposes.
        "GeometryIsSmall" => geometry_is_small: bool, boolean = false;
        /// X size of the shadow.
        "ShadowSizeX" => shadow_size_x: f32, decimal(0.0, 10_000.0) = 0.0;
        /// Y size of the shadow.
        "ShadowSizeY" => shadow_size_y: f32, decimal(0.0, 10_000.0) = 0.0;
        /// X offset of the shadow.
        "ShadowOffsetX" => shadow_offset_x: f32, decimal(-10_000.0, 10_000.0) = 0.0;
        /// Y offset of the shadow.
        "ShadowOffsetY" => shadow_offset_y: f32, decimal(-10_000.0, 10_000.0) = 0.0;
        /// Texture used by the projected shadow.
        "ShadowTexture" => shadow_texture: String, text = String::new();
        /// Delay before the object is occluded, in milliseconds.
        "OcclusionDelay" => occlusion_delay_frames: u32, duration = 0u32;
        /// Random scale variation applied per instance.
        "InstanceScaleFuzziness" => instance_scale_fuzziness: f32, decimal(0.0, 100.0) = 0.0;
        /// Rubble height while the structure is a ruin.
        "StructureRubbleHeight" => structure_rubble_height: f32, decimal(0.0, 1000.0) = 0.0;
        /// AI threat value.
        "ThreatValue" => threat_value: i32, integer(0, 1_000_000) = 0;
        /// Maximum number of this object that may exist at once.
        "MaxSimultaneousOfType" => max_simultaneous_of_type: i32, integer(0, 100_000) = 0;
        /// Link key used to group the simultaneous limit.
        "MaxSimultaneousLinkKey" => max_simultaneous_link_key: String, text = String::new();
        /// How well the object crushes others.
        "CrusherLevel" => crusher_level: i32, integer(0, 100) = 0;
        /// How well the object resists being crushed.
        "CrushableLevel" => crushable_level: i32, integer(0, 100) = 0;
        /// Sciences this object grants.
        "Science" => sciences: Vec<String>, names = Vec::new();
    }
}
