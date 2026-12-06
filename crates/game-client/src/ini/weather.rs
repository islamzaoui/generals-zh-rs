//! The `Weather` block callback from `GameData.ini`.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/Snow.cpp`
//! (`WeatherSetting::m_weatherSettingFieldParseTable` and `INI::parseWeatherDefinition`, whose
//! block token is `Weather` per `INI.cpp`'s block table).
//!
//! Upstream keeps one override chain of `WeatherSetting`; this port keeps one setting per block so
//! an override file simply yields a second value the loader can layer.

sage_ini::ini_block! {
    /// Snow/weather rendering settings.
    pub struct WeatherSetting : "Weather" {
        /// Snow particle texture.
        "SnowTexture" => snow_texture: String, text = String::new();
        /// Snow texture frequency scale on X.
        "SnowFrequencyScaleX" => snow_frequency_scale_x: f32, decimal(-1000.0, 1000.0) = 0.0;
        /// Snow texture frequency scale on Y.
        "SnowFrequencyScaleY" => snow_frequency_scale_y: f32, decimal(-1000.0, 1000.0) = 0.0;
        /// Snow wobble amplitude.
        "SnowAmplitude" => snow_amplitude: f32, decimal(0.0, 1000.0) = 0.0;
        /// Snow point size.
        "SnowPointSize" => snow_point_size: f32, decimal(0.0, 1000.0) = 0.0;
        /// Largest snow point size.
        "SnowMaxPointSize" => snow_max_point_size: f32, decimal(0.0, 1000.0) = 0.0;
        /// Smallest snow point size.
        "SnowMinPointSize" => snow_min_point_size: f32, decimal(0.0, 1000.0) = 0.0;
        /// Size of one snow quad.
        "SnowQuadSize" => snow_quad_size: f32, decimal(0.0, 1000.0) = 0.0;
        /// Dimensions of the snow volume around the camera.
        "SnowBoxDimensions" => snow_box_dimensions: f32, decimal(0.0, 10_000.0) = 0.0;
        /// Snow density inside the volume.
        "SnowBoxDensity" => snow_box_density: f32, decimal(0.0, 100_000.0) = 0.0;
        /// Fall velocity.
        "SnowVelocity" => snow_velocity: f32, decimal(0.0, 1000.0) = 0.0;
        /// Draw points as sprites.
        "SnowPointSprites" => snow_point_sprites: bool, boolean = false;
        /// Enable snow.
        "SnowEnabled" => snow_enabled: bool, boolean = false;
    }
}
