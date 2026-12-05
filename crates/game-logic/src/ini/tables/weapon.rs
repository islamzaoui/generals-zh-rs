//! `Weapon` blocks from `Weapon.ini`.
//!
//! Ported from: `GeneralsMD/Code/GameEngine/Source/GameLogic/Object/Weapon.cpp`
//! (`WeaponTemplate::TheWeaponTemplateFieldParseTable`).
//!
//! Fields whose upstream parser resolves another template (`FireFX`, `FireOCL`,
//! `HistoricBonusWeapon`, …) keep the referenced names as text or name lists until the FX-list,
//! OCL, and weapon stores exist in Phase 4.4.

use crate::ini::enums::{DamageType, DeathType};

crate::ini_block! {
    /// One weapon definition.
    pub struct WeaponTemplate : "Weapon" {
        /// Primary blast damage.
        "PrimaryDamage" => primary_damage: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Radius of the primary blast.
        "PrimaryDamageRadius" => primary_damage_radius: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Secondary blast damage.
        "SecondaryDamage" => secondary_damage: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Radius of the secondary blast.
        "SecondaryDamageRadius" => secondary_damage_radius: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Shock-wave amplitude applied to nearby particles.
        "ShockWaveAmount" => shock_wave_amount: f32, decimal(0.0, 100.0) = 0.0;
        /// Radius of the shock wave.
        "ShockWaveRadius" => shock_wave_radius: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Falloff of the shock wave at its edge.
        "ShockWaveTaperOff" => shock_wave_taper_off: f32, decimal(0.0, 100.0) = 0.0;
        /// Maximum firing range.
        "AttackRange" => attack_range: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Minimum firing range.
        "MinimumAttackRange" => minimum_attack_range: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Range at which the weapon requests assistance from nearby units.
        "RequestAssistRange" => request_assist_range: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Aim tolerance in degrees, stored in radians.
        "AcceptableAimDelta" => acceptable_aim_delta: f32, angle = 0.0;
        /// Scatter radius applied to missed shots.
        "ScatterRadius" => scatter_radius: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Scale applied to the scatter target.
        "ScatterTargetScalar" => scatter_target_scalar: f32, decimal(0.0, 100.0) = 0.0;
        /// Extra inaccuracy against infantry.
        "ScatterRadiusVsInfantry" => scatter_radius_vs_infantry: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Damage class of this weapon.
        "DamageType" => damage_type: DamageType, symbol = DamageType::Explosion;
        /// Object status applied to damaged targets (a single `ObjectStatusMaskType` bit name).
        "DamageStatusType" => damage_status_type: String, text = String::new();
        /// Death class reported by this weapon.
        "DeathType" => death_type: DeathType, symbol = DeathType::Normal;
        /// Projectile speed.
        "WeaponSpeed" => weapon_speed: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Minimum projectile speed.
        "MinWeaponSpeed" => min_weapon_speed: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Whether the speed scales with distance.
        "ScaleWeaponSpeed" => scale_weapon_speed: bool, boolean = false;
        /// Recoil in degrees, stored in radians.
        "WeaponRecoil" => weapon_recoil: f32, angle = 0.0;
        /// Lowest pitch the weapon can aim at, in degrees.
        "MinTargetPitch" => min_target_pitch: f32, angle = 0.0;
        /// Highest pitch the weapon can aim at, in degrees.
        "MaxTargetPitch" => max_target_pitch: f32, angle = 0.0;
        /// Cone angle used for radius damage against airborne targets, in degrees.
        "RadiusDamageAngle" => radius_damage_angle: f32, angle = 0.0;
        /// Template flung as the projectile.
        "ProjectileObject" => projectile_object: String, text = String::new();
        /// Sound played when firing.
        "FireSound" => fire_sound: String, text = String::new();
        /// Loop length of the fire sound in milliseconds.
        "FireSoundLoopTime" => fire_sound_loop_frames: u32, duration = 0u32;
        /// FX list spawned when firing, per veterancy level.
        "FireFX" => fire_fx: Vec<String>, names = Vec::new();
        /// FX list spawned when the projectile detonates, per veterancy level.
        "ProjectileDetonationFX" => projectile_detonation_fx: Vec<String>, names = Vec::new();
        /// OCL spawned when firing, per veterancy level.
        "FireOCL" => fire_ocl: Vec<String>, names = Vec::new();
        /// OCL spawned when the projectile detonates, per veterancy level.
        "ProjectileDetonationOCL" => projectile_detonation_ocl: Vec<String>, names = Vec::new();
        /// Particle system trailed by the projectile.
        "ProjectileExhaust" => projectile_exhaust: Vec<String>, names = Vec::new();
        /// Veterancy-specific `FireFX` override.
        "VeterancyFireFX" => veterancy_fire_fx: Vec<String>, names = Vec::new();
        /// Veterancy-specific `ProjectileDetonationFX` override.
        "VeterancyProjectileDetonationFX" => veterancy_projectile_detonation_fx: Vec<String>, names = Vec::new();
        /// Veterancy-specific `FireOCL` override.
        "VeterancyFireOCL" => veterancy_fire_ocl: Vec<String>, names = Vec::new();
        /// Veterancy-specific `ProjectileDetonationOCL` override.
        "VeterancyProjectileDetonationOCL" => veterancy_projectile_detonation_ocl: Vec<String>, names = Vec::new();
        /// Veterancy-specific `ProjectileExhaust` override.
        "VeterancyProjectileExhaust" => veterancy_projectile_exhaust: Vec<String>, names = Vec::new();
        /// Shots in one clip.
        "ClipSize" => clip_size: i32, integer(0, 10_000) = 0;
        /// Shots needed for the first continuous-fire tier.
        "ContinuousFireOne" => continuous_fire_one: i32, integer(0, 10_000) = 0;
        /// Shots needed for the second continuous-fire tier.
        "ContinuousFireTwo" => continuous_fire_two: i32, integer(0, 10_000) = 0;
        /// Coast time after a continuous burst ends, in milliseconds.
        "ContinuousFireCoast" => continuous_fire_coast_frames: u32, duration = 0u32;
        /// Idle time before an automatic reload, in milliseconds.
        "AutoReloadWhenIdle" => auto_reload_when_idle_frames: u32, duration = 0u32;
        /// Time to reload one clip, in milliseconds.
        "ClipReloadTime" => clip_reload_frames: u32, duration = 0u32;
        /// Delay between shots, one duration per barrel (milliseconds converted to frames).
        "DelayBetweenShots" => delay_between_shots_frames: Vec<u32>, durations = Vec::new();
        /// Shots fired per barrel in one volley.
        "ShotsPerBarrel" => shots_per_barrel: i32, integer(0, 100) = 1;
        /// Whether damage is applied at the weapon's own position.
        "DamageDealtAtSelfPosition" => damage_dealt_at_self_position: bool, boolean = false;
        /// Classes of object that radius damage affects.
        "RadiusDamageAffects" => radius_damage_affects: Vec<String>, names = Vec::new();
        /// Classes of object the projectile collides with.
        "ProjectileCollidesWith" => projectile_collides_with: Vec<String>, names = Vec::new();
        /// Target airborne vehicles (`WEAPON_ANTI_AIRBORNE_VEHICLE`).
        "AntiAirborneVehicle" => anti_airborne_vehicle: bool, boolean = false;
        /// Target ground objects (`WEAPON_ANTI_GROUND`).
        "AntiGround" => anti_ground: bool, boolean = false;
        /// Target projectiles (`WEAPON_ANTI_PROJECTILE`).
        "AntiProjectile" => anti_projectile: bool, boolean = false;
        /// Target small missiles (`WEAPON_ANTI_SMALL_MISSILE`).
        "AntiSmallMissile" => anti_small_missile: bool, boolean = false;
        /// Target mines (`WEAPON_ANTI_MINE`).
        "AntiMine" => anti_mine: bool, boolean = false;
        /// Target parachutes (`WEAPON_ANTI_PARACHUTE`).
        "AntiParachute" => anti_parachute: bool, boolean = false;
        /// Target airborne infantry (`WEAPON_ANTI_AIRBORNE_INFANTRY`).
        "AntiAirborneInfantry" => anti_airborne_infantry: bool, boolean = false;
        /// Target ballistic missiles (`WEAPON_ANTI_BALLISTIC_MISSILE`).
        "AntiBallisticMissile" => anti_ballistic_missile: bool, boolean = false;
        /// Clip reload behaviour (`TheWeaponReloadNames`).
        "AutoReloadsClip" => auto_reloads_clip: String, text = String::new();
        /// Projectile-stream visual name.
        "ProjectileStreamName" => projectile_stream_name: String, text = String::new();
        /// Laser visual name.
        "LaserName" => laser_name: String, text = String::new();
        /// Bone the laser visual attaches to.
        "LaserBoneName" => laser_bone_name: String, text = String::new();
        /// Weapon bonus set name.
        "WeaponBonus" => weapon_bonus: Vec<String>, names = Vec::new();
        /// Window for the historic bonus, in milliseconds.
        "HistoricBonusTime" => historic_bonus_frames: u32, duration = 0u32;
        /// Radius for the historic bonus.
        "HistoricBonusRadius" => historic_bonus_radius: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Number of historic bonus shots.
        "HistoricBonusCount" => historic_bonus_count: i32, integer(0, 1000) = 0;
        /// Weapon fired for the historic bonus.
        "HistoricBonusWeapon" => historic_bonus_weapon: String, text = String::new();
        /// Whether this weapon leeches its range from the target.
        "LeechRangeWeapon" => leech_range_weapon: bool, boolean = false;
        /// Scatter target as an `x y z` triplet.
        "ScatterTarget" => scatter_target: [f32; 3], coord3 = [0.0f32, 0.0, 0.0];
        /// Whether projectiles follow waypoints.
        "CapableOfFollowingWaypoints" => capable_of_following_waypoints: bool, boolean = false;
        /// Whether ammo pips are drawn for this weapon.
        "ShowsAmmoPips" => shows_ammo_pips: bool, boolean = false;
        /// Whether garrisoned buildings can be attacked.
        "AllowAttackGarrisonedBldgs" => allow_attack_garrisoned_buildings: bool, boolean = false;
        /// Whether the fire FX plays while stealthed.
        "PlayFXWhenStealthed" => play_fx_when_stealthed: bool, boolean = false;
        /// Delay before the attack lands, in milliseconds.
        "PreAttackDelay" => pre_attack_delay_frames: u32, duration = 0u32;
        /// Pre-fire behaviour (`TheWeaponPrefireNames`).
        "PreAttackType" => pre_attack_type: String, text = String::new();
        /// Range at which the weapon keeps firing after the target leaves attack range.
        "ContinueAttackRange" => continue_attack_range: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Delay before the suspend FX plays, in milliseconds.
        "SuspendFXDelay" => suspend_fx_delay_frames: u32, duration = 0u32;
        /// Whether a missile calls its own death when it detonates.
        "MissileCallsOnDie" => missile_calls_on_die: bool, boolean = false;
    }
}
