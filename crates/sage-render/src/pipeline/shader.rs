// Ported from: external/generals-game-code/Core/Libraries/Source/WWVegas/WW3D2/shader.cpp

use crate::RenderError;

// Used in doc comments below.
#[allow(unused_imports)]
use sage_w3d::W3dShader;

/// Specialized GPU pass types used by the scene submission path.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderPassKind {
    /// Depth-writing world geometry.
    Opaque,
    /// Four-layer or ordinary terrain geometry.
    Terrain,
    /// Alpha blended water surface.
    Water,
    /// Projected planar shadows with depth bias.
    Shadow,
    /// Pixel-space UI and HUD quads without a depth target.
    Sprite,
}

/// Scene lighting and fog inputs consumed by W3D material shading.
///
/// Values use linear color space. The renderer never invents a light direction
/// or fog color when the caller supplies this structure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderLighting {
    /// World-space direction pointing from a surface toward the directional light.
    pub direction_to_light: [f32; 3],
    /// Linear RGB intensity of the directional light.
    pub directional_color: [f32; 3],
    /// Linear RGB ambient illumination.
    pub ambient_color: [f32; 3],
    /// Linear RGBA fog color.
    pub fog_color: [f32; 4],
    /// Distance at which depth cue begins.
    pub fog_start: f32,
    /// Distance at which depth cue reaches full fog color.
    pub fog_end: f32,
    /// Enables depth cue for materials with W3D depth-cue attributes.
    pub fog_enabled: bool,
}

impl Default for RenderLighting {
    fn default() -> Self {
        Self {
            direction_to_light: [0.0, 0.0, 1.0],
            directional_color: [0.0; 3],
            ambient_color: [1.0; 3],
            fog_color: [0.0, 0.0, 0.0, 1.0],
            fog_start: 0.0,
            fog_end: 1.0,
            fog_enabled: false,
        }
    }
}

impl RenderLighting {
    /// Validates finite values, non-negative light intensities, and fog range.
    ///
    /// # Errors
    /// Returns an error when the direction is zero, values are non-finite,
    /// light colors are negative, or enabled fog has an invalid interval.
    pub fn validate(self) -> Result<(), RenderError> {
        let finite = self
            .direction_to_light
            .iter()
            .chain(self.directional_color.iter())
            .chain(self.ambient_color.iter())
            .chain(self.fog_color.iter())
            .all(|value| value.is_finite())
            && self.fog_start.is_finite()
            && self.fog_end.is_finite();
        let direction_length_squared = self.direction_to_light.iter().map(|v| v * v).sum::<f32>();
        if !finite
            || direction_length_squared <= 1.0e-12
            || self
                .directional_color
                .iter()
                .chain(self.ambient_color.iter())
                .any(|v| *v < 0.0)
            || (self.fog_enabled && self.fog_end <= self.fog_start)
        {
            return Err(RenderError::InvalidBatch(
                "invalid scene lighting or fog parameters".into(),
            ));
        }
        Ok(())
    }
}
