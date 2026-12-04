//! Deterministic math primitives for the SAGE engine (`WWMath` & `GameMath`).
//!
//! Uses `libm` (pure-Rust `fdlibm`) for transcendental operations to guarantee
//! bit-exact simulation parity across platforms and compilers.

#![warn(missing_docs)]

pub use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

/// Deterministic sine via `libm::sinf` (matches `GameMath` / `fdlibm`).
#[inline]
#[must_use]
pub fn sin_f32(radians: f32) -> f32 {
    libm::sinf(radians)
}

/// Deterministic cosine via `libm::cosf` (matches `GameMath` / `fdlibm`).
#[inline]
#[must_use]
pub fn cos_f32(radians: f32) -> f32 {
    libm::cosf(radians)
}

/// Deterministic square root via `libm::sqrtf`.
#[inline]
#[must_use]
pub fn sqrt_f32(value: f32) -> f32 {
    libm::sqrtf(value)
}

/// Deterministic `atan2` via `libm::atan2f`.
#[inline]
#[must_use]
pub fn atan2_f32(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trig_identities_are_deterministic() {
        let angle = 0.75_f32;
        let s = sin_f32(angle);
        let c = cos_f32(angle);
        assert!((s * s + c * c - 1.0).abs() < 1e-6);
    }
}
