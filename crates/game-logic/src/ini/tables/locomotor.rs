//! `Locomotor` blocks from `Locomotor.ini`.
//!
//! Ported from: `GeneralsMD/Code/GameEngine/Source/GameLogic/Object/Locomotor.cpp`
//! (`LocomotorTemplate::getFieldParse`) and the `LocomotorTemplate` constructor that supplies the
//! defaults below.

crate::ini_block! {
    /// One movement template.
    pub struct LocomotorTemplate : "Locomotor" {
        /// Surface classes this locomotor can move on (`TheLocomotorSurfaceTypeNames`).
        "Surfaces" => surfaces: Vec<String>, names = Vec::new();
        /// Maximum speed.
        "Speed" => speed: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Maximum speed while damaged; `-1` means "same as undamaged".
        "SpeedDamaged" => speed_damaged: f32, decimal(-1.0, 100_000.0) = -1.0;
        /// Maximum turn rate.
        "TurnRate" => turn_rate: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Maximum turn rate while damaged; `-1` means "same as undamaged".
        "TurnRateDamaged" => turn_rate_damaged: f32, decimal(-1.0, 100_000.0) = -1.0;
        /// Acceleration.
        "Acceleration" => acceleration: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Acceleration while damaged; `-1` means "same as undamaged".
        "AccelerationDamaged" => acceleration_damaged: f32, decimal(-1.0, 100_000.0) = -1.0;
        /// Lift acceleration.
        "Lift" => lift: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Lift acceleration while damaged; `-1` means "same as undamaged".
        "LiftDamaged" => lift_damaged: f32, decimal(-1.0, 100_000.0) = -1.0;
        /// Braking acceleration; the upstream default is a very large number.
        "Braking" => braking: f32, decimal(0.0, 1_000_000.0) = 99999.0;
        /// Minimum speed.
        "MinSpeed" => min_speed: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Minimum turn speed.
        "MinTurnSpeed" => min_turn_speed: f32, decimal(0.0, 1_000_000.0) = 99999.0;
        /// Preferred flight height above ground.
        "PreferredHeight" => preferred_height: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Damping applied while approaching the preferred height.
        "PreferredHeightDamping" => preferred_height_damping: f32, decimal(0.0, 100.0) = 1.0;
        /// Radius used while circling a target.
        "CirclingRadius" => circling_radius: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Extra 2D friction per second.
        "Extra2DFriction" => extra_2d_friction: f32, decimal(0.0, 100.0) = 0.0;
        /// Vertical speed limit.
        "SpeedLimitZ" => speed_limit_z: f32, decimal(0.0, 1_000_000.0) = 999_999.0;
        /// Maximum thrust angle, in degrees.
        "MaxThrustAngle" => max_thrust_angle: f32, angle = 0.0;
        /// Vertical behaviour (`TheLocomotorBehaviorZNames`).
        "ZAxisBehavior" => z_axis_behavior: String, text = String::new();
        /// Visual/behaviour class (`TheLocomotorAppearanceNames`).
        "Appearance" => appearance: String, text = String::new();
        /// Group movement priority (`TheLocomotorPriorityNames`).
        "GroupMovementPriority" => group_movement_priority: String, text = String::new();
        /// Pitch limit while accelerating, in degrees.
        "AccelerationPitchLimit" => acceleration_pitch_limit: f32, angle = 0.0;
        /// Pitch limit while decelerating, in degrees.
        "DecelerationPitchLimit" => deceleration_pitch_limit: f32, angle = 0.0;
        /// Bounce kick amount.
        "BounceAmount" => bounce_amount: f32, decimal(0.0, 1000.0) = 0.0;
        /// Suspension pitch stiffness.
        "PitchStiffness" => pitch_stiffness: f32, decimal(0.0, 1.0) = 0.1;
        /// Suspension roll stiffness.
        "RollStiffness" => roll_stiffness: f32, decimal(0.0, 1.0) = 0.1;
        /// Suspension pitch damping.
        "PitchDamping" => pitch_damping: f32, decimal(0.0, 1.0) = 0.9;
        /// Suspension roll damping.
        "RollDamping" => roll_damping: f32, decimal(0.0, 1.0) = 0.9;
        /// Roll applied by thrust.
        "ThrustRoll" => thrust_roll: f32, decimal(-100.0, 100.0) = 0.0;
        /// Rate of thrust wobble.
        "ThrustWobbleRate" => thrust_wobble_rate: f32, decimal(0.0, 1000.0) = 0.0;
        /// Minimum thrust wobble.
        "ThrustMinWobble" => thrust_min_wobble: f32, decimal(0.0, 1000.0) = 0.0;
        /// Maximum thrust wobble.
        "ThrustMaxWobble" => thrust_max_wobble: f32, decimal(0.0, 1000.0) = 0.0;
        /// Pitch response to vertical velocity.
        "PitchInDirectionOfZVelFactor" => pitch_in_direction_of_z_velocity_factor: f32, decimal(-100.0, 100.0) = 0.0;
        /// Pitch response to forward velocity.
        "ForwardVelocityPitchFactor" => forward_velocity_pitch_factor: f32, decimal(-100.0, 100.0) = 0.0;
        /// Roll response to lateral velocity.
        "LateralVelocityRollFactor" => lateral_velocity_roll_factor: f32, decimal(-100.0, 100.0) = 0.0;
        /// Pitch response to forward acceleration.
        "ForwardAccelerationPitchFactor" => forward_acceleration_pitch_factor: f32, decimal(-100.0, 100.0) = 0.0;
        /// Roll response to lateral acceleration.
        "LateralAccelerationRollFactor" => lateral_acceleration_roll_factor: f32, decimal(-100.0, 100.0) = 0.0;
        /// Uniform axial damping.
        "UniformAxialDamping" => uniform_axial_damping: f32, decimal(0.0, 100.0) = 1.0;
        /// Pivot offset used while turning.
        "TurnPivotOffset" => turn_pivot_offset: f32, decimal(-100.0, 100.0) = 0.0;
        /// Apply 2D friction while airborne.
        "Apply2DFrictionWhenAirborne" => apply_2d_friction_when_airborne: bool, boolean = false;
        /// Only move downhill.
        "DownhillOnly" => downhill_only: bool, boolean = false;
        /// Allow motive force while airborne.
        "AllowAirborneMotiveForce" => allow_airborne_motive_force: bool, boolean = false;
        /// Keep moving while dead.
        "LocomotorWorksWhenDead" => locomotor_works_when_dead: bool, boolean = false;
        /// Height at which the unit is considered airborne.
        "AirborneTargetingHeight" => airborne_targeting_height: i32, integer(0, 100_000) = i32::MAX;
        /// Keep the unit glued to the ground.
        "StickToGround" => stick_to_ground: bool, boolean = false;
        /// Allow reverse movement.
        "CanMoveBackwards" => can_move_backwards: bool, boolean = false;
        /// Whether this locomotor draws suspension wheels.
        "HasSuspension" => has_suspension: bool, boolean = false;
        /// Front wheel turn angle, in degrees.
        "FrontWheelTurnAngle" => front_wheel_turn_angle: f32, angle = 0.0;
        /// Maximum wheel extension.
        "MaximumWheelExtension" => maximum_wheel_extension: f32, decimal(0.0, 100.0) = 0.0;
        /// Maximum wheel compression.
        "MaximumWheelCompression" => maximum_wheel_compression: f32, decimal(0.0, 100.0) = 0.0;
        /// Distance at which the unit counts as arrived.
        "CloseEnoughDist" => close_enough_dist: f32, decimal(0.0, 100_000.0) = 1.0;
        /// Whether arrival is measured in 3D.
        "CloseEnoughDist3D" => close_enough_dist_3d: bool, boolean = false;
        /// Time spent sliding into place, in milliseconds.
        "SlideIntoPlaceTime" => slide_into_place_frames: u32, duration = 0u32;
        /// Wander width factor.
        "WanderWidthFactor" => wander_width_factor: f32, decimal(0.0, 100.0) = 0.0;
        /// Wander length factor.
        "WanderLengthFactor" => wander_length_factor: f32, decimal(0.0, 100.0) = 1.0;
        /// Radius around the wander point.
        "WanderAboutPointRadius" => wander_about_point_radius: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Rudder correction angle.
        "RudderCorrectionDegree" => rudder_correction_degree: f32, decimal(-100.0, 100.0) = 0.0;
        /// Rudder correction rate.
        "RudderCorrectionRate" => rudder_correction_rate: f32, decimal(-100.0, 100.0) = 0.0;
        /// Elevator correction angle.
        "ElevatorCorrectionDegree" => elevator_correction_degree: f32, decimal(-100.0, 100.0) = 0.0;
        /// Elevator correction rate.
        "ElevatorCorrectionRate" => elevator_correction_rate: f32, decimal(-100.0, 100.0) = 0.0;
    }
}
