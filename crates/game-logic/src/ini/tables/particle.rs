//! `ParticleSystem` blocks from `ParticleSystems.ini`.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/System/ParticleSys.cpp`
//! (`ParticleSystemTemplate` field table). Random-variable fields use the upstream
//! `parseGameClientRandomVariable` shape: a single value, or a `low high` pair.

crate::ini_block! {
    /// One particle-system definition.
    pub struct ParticleSystemTemplate : "ParticleSystem" {
        /// Particle priority class (`ParticlePriorityNames`).
        "Priority" => priority: String, text = String::new();
        /// Whether the system emits one shot and stops.
        "IsOneShot" => is_one_shot: bool, boolean = false;
        /// Rendering shader (`ParticleShaderTypeNames`).
        "Shader" => shader: String, text = String::new();
        /// Particle kind (`ParticleTypeNames`).
        "Type" => particle_type: String, text = String::new();
        /// Named particle type used instead of an inline definition.
        "ParticleName" => particle_name: String, text = String::new();
        /// Initial X angle range, in degrees.
        "AngleX" => angle_x: [f32; 2], pair = [0.0f32, 0.0];
        /// Initial Y angle range, in degrees.
        "AngleY" => angle_y: [f32; 2], pair = [0.0f32, 0.0];
        /// Initial Z angle range, in degrees.
        "AngleZ" => angle_z: [f32; 2], pair = [0.0f32, 0.0];
        /// X angular-rate range.
        "AngularRateX" => angular_rate_x: [f32; 2], pair = [0.0f32, 0.0];
        /// Y angular-rate range.
        "AngularRateY" => angular_rate_y: [f32; 2], pair = [0.0f32, 0.0];
        /// Z angular-rate range.
        "AngularRateZ" => angular_rate_z: [f32; 2], pair = [0.0f32, 0.0];
        /// Angular damping range.
        "AngularDamping" => angular_damping: [f32; 2], pair = [0.0f32, 0.0];
        /// Velocity damping range.
        "VelocityDamping" => velocity_damping: [f32; 2], pair = [0.0f32, 0.0];
        /// Gravity applied to each particle.
        "Gravity" => gravity: f32, decimal(-1000.0, 1000.0) = 0.0;
        /// Slave system spawned for every particle.
        "SlaveSystem" => slave_system: String, text = String::new();
        /// Position offset of the slave system.
        "SlavePosOffset" => slave_position_offset: [f32; 3], coord3 = [0.0f32, 0.0, 0.0];
        /// System attached to each particle.
        "PerParticleAttachedSystem" => per_particle_attached_system: String, text = String::new();
        /// Particle lifetime range, in frames.
        "Lifetime" => lifetime: [f32; 2], pair = [0.0f32, 0.0];
        /// Lifetime of the whole system, in frames.
        "SystemLifetime" => system_lifetime: u32, unsigned = 0u32;
        /// Initial size range.
        "Size" => size: [f32; 2], pair = [1.0f32, 1.0];
        /// Initial size change range.
        "StartSizeRate" => start_size_rate: [f32; 2], pair = [0.0f32, 0.0];
        /// Ongoing size change range.
        "SizeRate" => size_rate: [f32; 2], pair = [0.0f32, 0.0];
        /// Damping applied to the size change.
        "SizeRateDamping" => size_rate_damping: [f32; 2], pair = [0.0f32, 0.0];
        /// Volume depth used for volumetric drawing.
        "VolParticleDepth" => volume_particle_depth: u32, unsigned = 0u32;
    }
}
