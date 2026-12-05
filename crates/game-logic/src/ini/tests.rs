//! Behavioural tests for the typed INI field tables.

use crate::ini::block::{ParseError, parse_block, parse_block_lenient, parse_document};
use crate::ini::enums::{DamageType, DeathType};
use crate::ini::value::FieldError;
use crate::ini::{
    IniBlockDef,
    tables::{
        armor::ArmorTemplate, audio_event::AudioEventInfo, language::GlobalLanguage,
        locomotor::LocomotorTemplate, mapped_image::MappedImage, mouse::MouseCursor,
        object::ThingTemplate, particle::ParticleSystemTemplate, science::ScienceInfo,
        special_power::SpecialPowerTemplate, upgrade::UpgradeTemplate, video::Video,
        weapon::WeaponTemplate,
    },
};

fn parse<T: IniBlockDef>(source: &str) -> Result<T, ParseError> {
    let document = sage_ini::parse_ini(source, "test.ini").expect("tokenizes");
    assert_eq!(document.blocks.len(), 1, "expected one block");
    parse_block::<T>(&document.blocks[0])
}

fn parse_block_source(source: &str) -> sage_ini::IniBlock {
    let document = sage_ini::parse_ini(source, "test.ini").expect("tokenizes");
    document.blocks.into_iter().next().expect("one block")
}

#[test]
fn armor_defaults_every_damage_class_to_one() {
    let armor = parse::<ArmorTemplate>("Armor TankArmor\nEnd\n").unwrap();
    assert_eq!(armor.coefficients.len(), 30);
    assert!(
        armor
            .coefficients
            .iter()
            .all(|value| (*value - 1.0).abs() < f32::EPSILON)
    );
    assert_eq!(armor.coefficient(DamageType::SmallArms), 1.0);
}

#[test]
fn armor_applies_named_and_default_coefficients() {
    let armor = parse::<ArmorTemplate>(
        "Armor TankArmor\nArmor = DEFAULT 100%\nArmor = SMALL_ARMS 35%\nArmor = armor_piercing 250%\nEnd\n",
    )
    .unwrap();
    assert_eq!(armor.coefficient(DamageType::SmallArms), 0.35);
    assert_eq!(armor.coefficient(DamageType::ArmorPiercing), 2.5);
    assert_eq!(armor.coefficient(DamageType::Flame), 1.0);
}

#[test]
fn armor_reports_unknown_damage_classes_and_malformed_percentages() {
    let unknown = parse::<ArmorTemplate>("Armor A\nArmor = LASER_OF_DOOM 50%\nEnd\n").unwrap_err();
    assert!(matches!(
        unknown,
        ParseError::Field {
            value: FieldError::UnknownName { .. },
            ..
        }
    ));

    let malformed = parse::<ArmorTemplate>("Armor A\nArmor = SMALL_ARMS 35\nEnd\n").unwrap_err();
    assert!(matches!(
        malformed,
        ParseError::Field {
            value: FieldError::Percent(_),
            ..
        }
    ));
}

#[test]
fn science_starts_from_construction_defaults_and_overrides_them() {
    let defaults = parse::<ScienceInfo>("Science SCIENCE_Alpha\nEnd\n").unwrap();
    assert!(!defaults.is_grantable);
    assert_eq!(defaults.science_purchase_point_cost, 0);
    assert_eq!(defaults.prerequisite_sciences, Vec::<String>::new());
    assert_eq!(defaults.display_name, "");

    let placed = parse::<ScienceInfo>(
        "Science SCIENCE_Alpha\nDisplayName = GUI:ScienceAlpha\nPrerequisiteSciences = SCIENCE_ONE SCIENCE_TWO\nSciencePurchasePointCost = 2\nIsGrantable = Yes\nEnd\n",
    )
    .unwrap();
    assert_eq!(placed.display_name, "GUI:ScienceAlpha");
    assert_eq!(
        placed.prerequisite_sciences,
        ["SCIENCE_ONE".to_owned(), "SCIENCE_TWO".to_owned()]
    );
    assert_eq!(placed.science_purchase_point_cost, 2);
    assert!(placed.is_grantable);
}

#[test]
fn science_clamps_costs_and_rejects_bad_booleans() {
    let clamped = parse::<ScienceInfo>(
        "Science S\nSciencePurchasePointCost = 5000\nSciencePurchasePointCost = 4000\nEnd\n",
    )
    .unwrap();
    assert_eq!(clamped.science_purchase_point_cost, 1000);

    let bad = parse::<ScienceInfo>("Science S\nIsGrantable = Maybe\nEnd\n").unwrap_err();
    assert!(matches!(
        bad,
        ParseError::Field {
            value: FieldError::Boolean(_),
            ..
        }
    ));
}

#[test]
fn unknown_fields_are_typed_errors_and_lenient_mode_collects_them() {
    let block = parse_block_source("Science S\nNotAField = 1\nIsGrantable = Yes\nOther = 2\nEnd\n");
    let error = parse_block::<ScienceInfo>(&block).unwrap_err();
    assert!(matches!(error, ParseError::UnknownField { ref field, .. } if field == "NotAField"));

    let (value, unknown) = parse_block_lenient::<ScienceInfo>(&block).unwrap();
    assert!(value.is_grantable, "known fields still apply");
    assert_eq!(unknown.len(), 2);
    assert_eq!(unknown[0].field, "NotAField");
    assert_eq!(unknown[1].field, "Other");
    assert_eq!(unknown[0].block, "Science");
}

#[test]
fn a_mismatched_block_token_is_rejected() {
    let document = sage_ini::parse_ini("Weapon X\nEnd\n", "test.ini").unwrap();
    assert!(matches!(
        parse_block::<ScienceInfo>(&document.blocks[0]),
        Err(ParseError::WrongBlock {
            expected: "Science",
            ..
        })
    ));
}

#[test]
fn upgrade_reads_costs_and_keeps_unknown_famillies_as_text() {
    let upgrade = parse::<UpgradeTemplate>(
        "Upgrade UpgradeAmericaLaser\nDisplayName = GUI:UpgradeAmerica\nType = UPGRADE\nBuildTime = 30\nBuildCost = 1500\nEnd\n",
    )
    .unwrap();
    assert_eq!(upgrade.display_name, "GUI:UpgradeAmerica");
    assert_eq!(upgrade.upgrade_type, "UPGRADE");
    assert_eq!(upgrade.build_time, 30.0);
    assert_eq!(upgrade.build_cost, 1500);

    let clamped =
        parse::<UpgradeTemplate>("Upgrade U\nBuildCost = -5\nBuildTime = 9000\nEnd\n").unwrap();
    assert_eq!(clamped.build_cost, 0);
    assert_eq!(clamped.build_time, 3600.0);
}

#[test]
fn special_power_converts_durations_and_optional_sciences() {
    let power = parse::<SpecialPowerTemplate>(
        "SpecialPower SpecialPowerArtilleryBarrage\nReloadTime = 2000\nRequiredScience = SCIENCE_ARTILLERY\nPublicTimer = Yes\nViewObjectRange = 250\nEnd\n",
    )
    .unwrap();
    assert_eq!(power.reload_time_frames, 60);
    assert_eq!(power.required_science.as_deref(), Some("SCIENCE_ARTILLERY"));
    assert_eq!(power.view_object_range, 250.0);
    assert!(power.public_timer);
    assert_eq!(power.detection_time_frames, 0);

    let absent =
        parse::<SpecialPowerTemplate>("SpecialPower P\nRequiredScience = None\nEnd\n").unwrap();
    assert_eq!(absent.required_science, None);
    assert!(!absent.shared_synced_timer);
}

#[test]
fn weapon_resolves_enums_and_converts_angles_durations_and_ranges() {
    let weapon = parse::<WeaponTemplate>(
        "Weapon TankShell\nPrimaryDamage = 50\nPrimaryDamageRadius = 5\nAttackRange = 150\nDamageType = ARMOR_PIERCING\nDeathType = EXPLODED\nWeaponSpeed = 600\nAcceptableAimDelta = 45\nFireSoundLoopTime = 1000\nDelayBetweenShots = 100 200\nClipSize = 1\nAntiGround = Yes\nEnd\n",
    )
    .unwrap();
    assert_eq!(weapon.damage_type, DamageType::ArmorPiercing);
    assert_eq!(weapon.death_type, DeathType::Exploded);
    assert_eq!(weapon.attack_range, 150.0);
    assert!((weapon.acceptable_aim_delta - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
    assert_eq!(weapon.fire_sound_loop_frames, 30);
    assert_eq!(weapon.delay_between_shots_frames, [3, 6]);
    assert_eq!(weapon.clip_size, 1);
    assert!(weapon.anti_ground);
    assert!(!weapon.anti_airborne_vehicle);
}

#[test]
fn weapon_defaults_and_clamping_match_the_upstream_constructor() {
    let defaults = parse::<WeaponTemplate>("Weapon W\nEnd\n").unwrap();
    assert_eq!(defaults.damage_type, DamageType::Explosion);
    assert_eq!(defaults.death_type, DeathType::Normal);
    assert_eq!(defaults.clip_size, 0);
    assert_eq!(defaults.shots_per_barrel, 1);
    assert_eq!(defaults.scatter_target, [0.0, 0.0, 0.0]);

    let clamped =
        parse::<WeaponTemplate>("Weapon W\nAttackRange = 900000\nPrimaryDamage = -10\nEnd\n")
            .unwrap();
    assert_eq!(clamped.attack_range, 100_000.0);
    assert_eq!(clamped.primary_damage, 0.0);
}

#[test]
fn weapon_rejects_unknown_enum_names_and_bad_coordinates() {
    let unknown = parse::<WeaponTemplate>("Weapon W\nDamageType = NUCLEAR\nEnd\n").unwrap_err();
    assert!(matches!(
        unknown,
        ParseError::Field {
            value: FieldError::UnknownName { kind, .. },
            ..
        } if kind == "damage type"
    ));

    let bad_coord = parse::<WeaponTemplate>("Weapon W\nScatterTarget = 1 2\nEnd\n").unwrap_err();
    assert!(matches!(
        bad_coord,
        ParseError::Field {
            value: FieldError::Coordinate { expected: 3, .. },
            ..
        }
    ));
}

#[test]
fn locomotor_uses_damaged_fallbacks_and_defaults() {
    let defaults = parse::<LocomotorTemplate>("Locomotor TankLocomotor\nEnd\n").unwrap();
    assert_eq!(defaults.speed_damaged, -1.0);
    assert_eq!(defaults.acceleration_damaged, -1.0);
    assert_eq!(defaults.braking, 99999.0);
    assert_eq!(defaults.min_turn_speed, 99999.0);
    assert_eq!(defaults.speed_limit_z, 999_999.0);
    assert_eq!(defaults.preferred_height_damping, 1.0);
    assert_eq!(defaults.pitch_stiffness, 0.1);
    assert_eq!(defaults.roll_damping, 0.9);
    assert_eq!(defaults.close_enough_dist, 1.0);
    assert_eq!(defaults.wander_length_factor, 1.0);

    let placed = parse::<LocomotorTemplate>(
        "Locomotor TankLocomotor\nSurfaces = GROUND RUBBER\nSpeed = 40\nSpeedDamaged = -1\nTurnRate = 180\nMaxThrustAngle = 90\nSlideIntoPlaceTime = 500\nCanMoveBackwards = Yes\nEnd\n",
    )
    .unwrap();
    assert_eq!(placed.surfaces, ["GROUND".to_owned(), "RUBBER".to_owned()]);
    assert_eq!(placed.speed, 40.0);
    assert!((placed.max_thrust_angle - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    assert_eq!(placed.slide_into_place_frames, 15);
    assert!(placed.can_move_backwards);
}

#[test]
fn locomotor_clamps_negative_speeds_and_reports_bad_numbers() {
    let clamped = parse::<LocomotorTemplate>(
        "Locomotor L\nSpeed = -50\nBraking = 5000000\nAirborneTargetingHeight = 400000\nEnd\n",
    )
    .unwrap();
    assert_eq!(clamped.speed, 0.0);
    assert_eq!(clamped.braking, 1_000_000.0);
    assert_eq!(clamped.airborne_targeting_height, 100_000);

    let bad = parse::<LocomotorTemplate>("Locomotor L\nSpeed = fast\nEnd\n").unwrap_err();
    assert!(matches!(
        bad,
        ParseError::Field {
            value: FieldError::Real(_),
            ..
        }
    ));
}

#[test]
fn object_template_reads_names_colors_and_scalars() {
    let template = parse::<ThingTemplate>(
        "Object AmericaTankCrusader\nDisplayName = OBJECT:TankCrusader\nSide = America\nKindOf = SELECTABLE CAN_ATTACK\nPrerequisites = SCIENCE_TANK SCIENCE_CRUSADER\nBuildCost = 800\nBuildTime = 10\nRefundValue = 50\nScale = 1.5\nDisplayColor = R:10 G:20 B:30\nVisionRange = 180\nEnd\n",
    )
    .unwrap();
    assert_eq!(template.display_name, "OBJECT:TankCrusader");
    assert_eq!(template.side, "America");
    assert_eq!(
        template.kind_of,
        ["SELECTABLE".to_owned(), "CAN_ATTACK".to_owned()]
    );
    assert_eq!(template.prerequisites.len(), 2);
    assert_eq!(template.build_cost, 800);
    assert_eq!(template.build_time, 10.0);
    assert_eq!(template.scale, 1.5);
    assert_eq!(template.display_color, [10, 20, 30, 255]);
    assert_eq!(template.vision_range, 180.0);
    assert_eq!(template.scale, 1.5);
}

#[test]
fn object_defaults_are_the_upstream_zero_values() {
    let defaults = parse::<ThingTemplate>("Object SomeObject\nEnd\n").unwrap();
    assert_eq!(defaults.scale, 1.0);
    assert_eq!(defaults.display_color, [255, 255, 255, 255]);
    assert!(!defaults.buildable);
    assert_eq!(defaults.build_cost, 0);
    assert_eq!(defaults.crusher_level, 0);
    assert_eq!(defaults.kind_of, Vec::<String>::new());
}

#[test]
fn object_sub_block_fields_are_reported_until_phase_4() {
    // `ArmorSet` opens its own field table over module objects; until then it must surface as a
    // diagnosable unknown field rather than being dropped.
    let block = parse_block_source("Object X\nArmorSet\nArmor = TankArmor\nEnd\n");
    let (_, unknown) = parse_block_lenient::<ThingTemplate>(&block).unwrap();
    assert_eq!(
        unknown
            .iter()
            .map(|field| field.field.as_str())
            .collect::<Vec<_>>(),
        ["ArmorSet", "Armor"]
    );
}

#[test]
fn particle_system_parses_random_variable_pairs() {
    let system = parse::<ParticleSystemTemplate>(
        "ParticleSystem TankTracksDust\nPriority = AREA_EFFECT\nIsOneShot = No\nAngleZ = 0 360\nLifetime = 30 60\nSize = 0.5\nGravity = -3\nSlavePosOffset = X:1 Y:2 Z:3\nEnd\n",
    )
    .unwrap();
    assert_eq!(system.priority, "AREA_EFFECT");
    assert_eq!(system.angle_z, [0.0, 360.0]);
    assert_eq!(system.lifetime, [30.0, 60.0]);
    assert_eq!(system.size, [0.5, 0.5], "a single value sets both bounds");
    assert_eq!(system.gravity, -3.0);
    assert_eq!(system.slave_position_offset, [1.0, 2.0, 3.0]);
    assert_eq!(system.size_rate, [0.0, 0.0]);

    let bad =
        parse::<ParticleSystemTemplate>("ParticleSystem P\nAngleX = 1 2 3\nEnd\n").unwrap_err();
    assert!(matches!(
        bad,
        ParseError::Field {
            value: FieldError::Arity(3),
            ..
        }
    ));
}

#[test]
fn mapped_image_reads_atlas_coordinates_and_status() {
    let image = parse::<MappedImage>(
        "MappedImage Buttons/Ok\nTexture = buttons.tga\nTextureWidth = 256\nTextureHeight = 128\nCoords = Left:0 Top:0 Right:32 Bottom:32\nStatus = ENABLED DRAWABLE\nEnd\n",
    )
    .unwrap();
    assert_eq!(image.texture, "buttons.tga");
    assert_eq!(image.texture_width, 256);
    assert_eq!(image.coords, [0, 0, 32, 32]);
    assert_eq!(image.status.len(), 2);

    let bad = parse::<MappedImage>("MappedImage I\nCoords = Left:0 Top:0\nEnd\n").unwrap_err();
    assert!(matches!(
        bad,
        ParseError::Field {
            value: FieldError::Coordinate { expected: 4, .. },
            ..
        }
    ));
}

#[test]
fn mouse_cursor_parses_hot_spots_and_defaults() {
    let defaults = parse::<MouseCursor>("Mouse Default\nEnd\n").unwrap();
    assert!(defaults.loop_animation);
    assert_eq!(defaults.frames, 1);
    assert_eq!(defaults.hot_spot, [16, 16]);
    assert_eq!(defaults.fps, 20.0);
    assert_eq!(defaults.directions, 1);
    assert_eq!(defaults.w3d_scale, 1.0);

    let cursor = parse::<MouseCursor>(
        "Mouse Attack\nCursorText = ATTACK\nHotSpot = X:7 Y:9\nFrames = 12\nFPS = 30\nImage = cursors/attack.tga\nEnd\n",
    )
    .unwrap();
    assert_eq!(cursor.cursor_text, "ATTACK");
    assert_eq!(cursor.hot_spot, [7, 9]);
    assert_eq!(cursor.frames, 12);
    assert_eq!(cursor.fps, 30.0);
}

#[test]
fn audio_event_converts_percentages_and_pairs() {
    let event = parse::<AudioEventInfo>(
        "AudioEvent TankMoveStart\nFilename = tank_move.wav\nVolume = 80%\nVolumeShift = 10%\nPitchShift = 1 1.2\nDelay = 0.1 0.2\nLimit = 3\nSounds = a.wav b.wav\nMinRange = 20\nMaxRange = 60\nEnd\n",
    )
    .unwrap();
    assert_eq!(event.volume, 0.8);
    assert!((event.volume_shift - 0.1).abs() < 1e-6);
    assert_eq!(event.pitch_shift, [1.0, 1.2]);
    assert_eq!(event.delay, [0.1, 0.2]);
    assert_eq!(event.limit, 3);
    assert_eq!(event.sounds, ["a.wav".to_owned(), "b.wav".to_owned()]);
    assert_eq!(event.max_range, 60.0);

    let defaults = parse::<AudioEventInfo>("AudioEvent X\nEnd\n").unwrap();
    assert_eq!(defaults.volume, 1.0);
    assert_eq!(defaults.low_pass_cutoff, 1.0);
    assert_eq!(defaults.pitch_shift, [1.0, 1.0]);
}

#[test]
fn language_and_video_tables_load_their_scalars() {
    let language = parse::<GlobalLanguage>(
        "Language\nUnicodeFontName = Arial Unicode MS\nResolutionFontAdjustment = 4\nUseHardWordWrap = Yes\nMilitaryCaptionSpeed = 30\nEnd\n",
    )
    .unwrap();
    assert_eq!(language.unicode_font_name, "Arial Unicode MS");
    assert_eq!(language.resolution_font_adjustment, 4.0);
    assert!(language.use_hard_word_wrap);
    assert_eq!(language.military_caption_speed, 30);

    let video =
        parse::<Video>("Video AmericasIntro\nFilename = AmericasIntro.vp6\nComment = intro\nEnd\n")
            .unwrap();
    assert_eq!(video.filename, "AmericasIntro.vp6");
    assert_eq!(video.comment, "intro");
}

#[test]
fn document_parsing_selects_only_the_requested_block_kind() {
    let document = sage_ini::parse_ini(
        "Science SCIENCE_One\nIsGrantable = Yes\nEnd\nUpgrade UpgradeOne\nBuildCost = 5\nEnd\nScience SCIENCE_Two\nEnd\n",
        "test.ini",
    )
    .unwrap();
    let sciences = parse_document::<ScienceInfo>(&document).unwrap();
    assert_eq!(sciences.len(), 2);
    assert_eq!(sciences[0].name.as_deref(), Some("SCIENCE_One"));
    assert!(sciences[0].value.is_grantable);
    assert_eq!(sciences[1].name.as_deref(), Some("SCIENCE_Two"));
    assert!(!sciences[1].value.is_grantable);

    let upgrades = parse_document::<UpgradeTemplate>(&document).unwrap();
    assert_eq!(upgrades.len(), 1);
    assert_eq!(upgrades[0].value.build_cost, 5);
}
