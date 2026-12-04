//! Deterministic scalar math and `WWMath` fast lookup routines.
//!
//! Ported from: `Core/Libraries/Source/WWVegas/WWMath/wwmath.h` and `wwmath.cpp`.
//! The scalar backend calls Rust's libm implementation. The pinned C++ build
//! can select the separate `GameMath` C library; bit-for-bit cross-language
//! parity must be established with shared golden vectors before being claimed.

use std::sync::OnceLock;

/// `WWMath` epsilon.
pub const WWMATH_EPSILON: f32 = 0.0001;
/// Squared `WWMath` epsilon.
pub const WWMATH_EPSILON2: f32 = WWMATH_EPSILON * WWMATH_EPSILON;
/// Half pi using the original `WWMath` literal.
pub const WWMATH_HALF_PI: f32 = f32::from_bits(0x3FC9_0FDB);
/// Pi using the original `WWMath` literal.
pub const WWMATH_PI: f32 = f32::from_bits(0x4049_0FDB);
/// Two pi using the original `WWMath` literal.
pub const WWMATH_TWO_PI: f32 = f32::from_bits(0x40C9_0FDB);
/// Square root of two using the original `WWMath` literal.
pub const WWMATH_SQRT2: f32 = f32::from_bits(0x3FB5_04F3);
/// Square root of three using the original `WWMath` literal.
pub const WWMATH_SQRT3: f32 = f32::from_bits(0x3FDD_B3D7);
/// Reciprocal square root of two using the original `WWMath` literal.
pub const WWMATH_OOSQRT2: f32 = f32::from_bits(0x3F35_04F3);
/// Reciprocal square root of three using the original `WWMath` literal.
pub const WWMATH_OOSQRT3: f32 = f32::from_bits(0x3F13_CD3A);
/// Number of entries in the original fast arc lookup tables.
pub const ARC_TABLE_SIZE: usize = 1024;
/// Number of entries in the original fast sine lookup tables.
pub const SIN_TABLE_SIZE: usize = 1024;

/// Returns deterministic single-precision sine.
#[inline]
#[must_use]
pub fn sin_f32(value: f32) -> f32 {
    libm::sinf(value)
}
/// Returns deterministic single-precision cosine.
#[inline]
#[must_use]
pub fn cos_f32(value: f32) -> f32 {
    libm::cosf(value)
}
/// Returns deterministic single-precision tangent.
#[inline]
#[must_use]
pub fn tan_f32(value: f32) -> f32 {
    libm::tanf(value)
}
/// Returns deterministic single-precision inverse sine.
#[inline]
#[must_use]
pub fn asin_f32(value: f32) -> f32 {
    libm::asinf(value)
}
/// Returns deterministic single-precision inverse cosine.
#[inline]
#[must_use]
pub fn acos_f32(value: f32) -> f32 {
    libm::acosf(value)
}
/// Returns deterministic single-precision inverse tangent.
#[inline]
#[must_use]
pub fn atan_f32(value: f32) -> f32 {
    libm::atanf(value)
}
/// Returns deterministic single-precision atan2 (Y, X).
#[inline]
#[must_use]
pub fn atan2_f32(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}
/// Returns deterministic single-precision square root.
#[inline]
#[must_use]
pub fn sqrt_f32(value: f32) -> f32 {
    libm::sqrtf(value)
}
/// Returns deterministic single-precision inverse square root.
#[inline]
#[must_use]
pub fn inverse_sqrt_f32(value: f32) -> f32 {
    1.0 / sqrt_f32(value)
}
/// Returns deterministic single-precision power.
#[inline]
#[must_use]
pub fn pow_f32(base: f32, exponent: f32) -> f32 {
    libm::powf(base, exponent)
}
/// Returns deterministic single-precision exponential.
#[inline]
#[must_use]
pub fn exp_f32(value: f32) -> f32 {
    libm::expf(value)
}
/// Returns deterministic single-precision natural logarithm.
#[inline]
#[must_use]
pub fn log_f32(value: f32) -> f32 {
    libm::logf(value)
}
/// Returns deterministic single-precision base-ten logarithm.
#[inline]
#[must_use]
pub fn log10_f32(value: f32) -> f32 {
    libm::log10f(value)
}
/// Returns deterministic single-precision floor.
#[inline]
#[must_use]
pub fn floor_f32(value: f32) -> f32 {
    libm::floorf(value)
}
/// Returns deterministic single-precision ceiling.
#[inline]
#[must_use]
pub fn ceil_f32(value: f32) -> f32 {
    libm::ceilf(value)
}
/// Returns deterministic single-precision absolute value.
#[inline]
#[must_use]
pub fn abs_f32(value: f32) -> f32 {
    libm::fabsf(value)
}
/// Returns deterministic single-precision hyperbolic sine.
#[inline]
#[must_use]
pub fn sinh_f32(value: f32) -> f32 {
    libm::sinhf(value)
}
/// Returns deterministic single-precision hyperbolic cosine.
#[inline]
#[must_use]
pub fn cosh_f32(value: f32) -> f32 {
    libm::coshf(value)
}
/// Returns deterministic single-precision hyperbolic tangent.
#[inline]
#[must_use]
pub fn tanh_f32(value: f32) -> f32 {
    libm::tanhf(value)
}
/// Returns deterministic single-precision rounded value using floor(x + 0.5).
#[inline]
#[must_use]
pub fn round_f32(value: f32) -> f32 {
    floor_f32(value + 0.5)
}
/// Returns deterministic double-precision sine.
#[inline]
#[must_use]
pub fn sin_f64(value: f64) -> f64 {
    libm::sin(value)
}
/// Returns deterministic double-precision cosine.
#[inline]
#[must_use]
pub fn cos_f64(value: f64) -> f64 {
    libm::cos(value)
}
/// Returns deterministic double-precision tangent.
#[inline]
#[must_use]
pub fn tan_f64(value: f64) -> f64 {
    libm::tan(value)
}
/// Returns deterministic double-precision inverse sine.
#[inline]
#[must_use]
pub fn asin_f64(value: f64) -> f64 {
    libm::asin(value)
}
/// Returns deterministic double-precision inverse cosine.
#[inline]
#[must_use]
pub fn acos_f64(value: f64) -> f64 {
    libm::acos(value)
}
/// Returns deterministic double-precision inverse tangent.
#[inline]
#[must_use]
pub fn atan_f64(value: f64) -> f64 {
    libm::atan(value)
}
/// Returns deterministic double-precision hyperbolic tangent.
#[inline]
#[must_use]
pub fn tanh_f64(value: f64) -> f64 {
    libm::tanh(value)
}
/// Returns deterministic double-precision exponential.
#[inline]
#[must_use]
pub fn exp_f64(value: f64) -> f64 {
    libm::exp(value)
}
/// Returns deterministic double-precision natural logarithm.
#[inline]
#[must_use]
pub fn log_f64(value: f64) -> f64 {
    libm::log(value)
}
/// Returns deterministic double-precision base-ten logarithm.
#[inline]
#[must_use]
pub fn log10_f64(value: f64) -> f64 {
    libm::log10(value)
}
/// Returns deterministic double-precision square root.
#[inline]
#[must_use]
pub fn sqrt_f64(value: f64) -> f64 {
    libm::sqrt(value)
}
/// Returns deterministic double-precision power.
#[inline]
#[must_use]
pub fn pow_f64(base: f64, exponent: f64) -> f64 {
    libm::pow(base, exponent)
}
/// Returns deterministic double-precision atan2 (Y, X).
#[inline]
#[must_use]
pub fn atan2_f64(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}
/// Returns deterministic double-precision floor.
#[inline]
#[must_use]
pub fn floor_f64(value: f64) -> f64 {
    libm::floor(value)
}
/// Returns deterministic double-precision ceiling.
#[inline]
#[must_use]
pub fn ceil_f64(value: f64) -> f64 {
    libm::ceil(value)
}

/// Clamps a value using the original ordered comparisons.
#[must_use]
pub fn clamp_f32(value: f32, minimum: f32, maximum: f32) -> f32 {
    if value < minimum {
        minimum
    } else if value > maximum {
        maximum
    } else {
        value
    }
}

/// Clamps an integer to an inclusive interval.
#[must_use]
pub fn clamp_i32(value: i32, minimum: i32, maximum: i32) -> i32 {
    if value < minimum {
        minimum
    } else if value > maximum {
        maximum
    } else {
        value
    }
}

/// Applies the original one-wrap correction and then clamps to the interval.
#[must_use]
pub fn wrap_f32(mut value: f32, minimum: f32, maximum: f32) -> f32 {
    let width = maximum - minimum;
    if value >= maximum {
        value -= width;
    }
    if value < minimum {
        value += width;
    }
    if value < minimum {
        value = minimum;
    }
    if value > maximum {
        value = maximum;
    }
    value
}

/// Returns the minimum using `WWMath`'s explicit comparison semantics.
#[must_use]
pub fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}
/// Returns the maximum using `WWMath`'s explicit comparison semantics.
#[must_use]
pub fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}
/// Linear interpolation, preserving the original operation order.
#[must_use]
pub fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Returns the interpolation parameter for a value between two endpoints.
#[must_use]
pub fn inverse_lerp_f32(a: f32, b: f32, value: f32) -> f32 {
    (value - a) / (b - a)
}
/// Normalizes an angle to the interval [-pi, pi).
#[must_use]
pub fn normalize_angle(radians: f32) -> f32 {
    radians - (WWMATH_TWO_PI * floor_f32((radians + WWMATH_PI) / WWMATH_TWO_PI))
}
/// True if a value is a finite float.
#[must_use]
pub fn is_valid_f32(value: f32) -> bool {
    value.is_finite()
}
/// True if an unsigned value is a non-zero power of two.
#[must_use]
pub const fn is_power_of_two(value: u32) -> bool {
    value.is_power_of_two()
}
/// Returns whether the sign bit is clear, matching `WWMath`'s bit-level predicate.
#[must_use]
pub fn fast_is_float_positive(value: f32) -> bool {
    value.to_bits() & 0x8000_0000 == 0
}
/// Converts a float to an integer by truncating toward zero.
#[must_use]
pub fn float_to_int_chop(value: f32) -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    {
        value as i32
    }
}
/// Converts a float to an integer by rounding toward negative infinity.
#[must_use]
pub fn float_to_int_floor(value: f32) -> i32 {
    #[allow(clippy::cast_possible_truncation)]
    {
        floor_f32(value) as i32
    }
}
/// Returns the signed bit representation of a float.
#[must_use]
pub const fn float_as_int(value: f32) -> i32 {
    i32::from_ne_bytes(value.to_bits().to_ne_bytes())
}

// All table indices fit in u16, which converts to f32 without precision loss.
const ARC_HALF_SIZE_F32: f32 = 512.0;
const SIN_TABLE_SIZE_F32: f32 = 1024.0;

fn table_index_as_f32(index: usize) -> f32 {
    f32::from(u16::try_from(index).expect("lookup table index fits in u16"))
}

fn arc_half_size_as_isize() -> isize {
    isize::try_from(ARC_TABLE_SIZE / 2).expect("arc table half-size fits in isize")
}

// Inputs are range-checked by the lookup functions before this conversion.
#[allow(clippy::cast_possible_truncation)]
fn bounded_floor_as_isize(value: f32) -> isize {
    value as isize
}

fn isize_to_exact_f32(value: isize) -> f32 {
    f32::from(i16::try_from(value).expect("arc table index fits in i16"))
}

// rem_euclid bounds the value to [0, SIN_TABLE_SIZE), where it remains integer-valued.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn nonnegative_table_position_as_usize(value: f32) -> usize {
    value as usize
}

struct FastMathTables {
    acos: [f32; ARC_TABLE_SIZE],
    asin: [f32; ARC_TABLE_SIZE],
    sin: [f32; SIN_TABLE_SIZE],
    inverse_sin: [f32; SIN_TABLE_SIZE],
}

static TABLES: OnceLock<FastMathTables> = OnceLock::new();

fn tables() -> &'static FastMathTables {
    TABLES.get_or_init(|| {
        let acos = std::array::from_fn(|index| {
            let sample = (table_index_as_f32(index) - ARC_HALF_SIZE_F32)
                * (1.0 / ARC_HALF_SIZE_F32);
            acos_f32(sample)
        });
        let asin = std::array::from_fn(|index| {
            let sample = (table_index_as_f32(index) - ARC_HALF_SIZE_F32)
                * (1.0 / ARC_HALF_SIZE_F32);
            asin_f32(sample)
        });
        let sin = std::array::from_fn(|index| {
            let angle = table_index_as_f32(index) * WWMATH_TWO_PI / SIN_TABLE_SIZE_F32;
            sin_f32(angle)
        });
        let inverse_sin = std::array::from_fn(|index| {
            if index == 0 {
                f32::MAX
            } else {
                1.0 / sin[index]
            }
        });
        FastMathTables {
            acos,
            asin,
            sin,
            inverse_sin,
        }
    })
}

/// Fast table-interpolated acos, falling back near the end points.
#[must_use]
pub fn fast_acos_f32(value: f32) -> f32 {
    if !value.is_finite() || abs_f32(value) > 0.975 {
        return acos_f32(value);
    }
    let position = value * ARC_HALF_SIZE_F32;
    let lower = bounded_floor_as_isize(position);
    let fraction = position - isize_to_exact_f32(lower);
    let index = usize::try_from(lower + arc_half_size_as_isize())
        .expect("bounded arc lookup index is nonnegative");
    let table = &tables().acos;
    (1.0 - fraction) * table[index] + fraction * table[index + 1]
}

/// Fast table-interpolated asin, falling back near the end points.
#[must_use]
pub fn fast_asin_f32(value: f32) -> f32 {
    if !value.is_finite() || abs_f32(value) > 0.975 {
        return asin_f32(value);
    }
    let position = value * ARC_HALF_SIZE_F32;
    let lower = bounded_floor_as_isize(position);
    let fraction = position - isize_to_exact_f32(lower);
    let index = usize::try_from(lower + arc_half_size_as_isize())
        .expect("bounded arc lookup index is nonnegative");
    let table = &tables().asin;
    (1.0 - fraction) * table[index] + fraction * table[index + 1]
}

fn interpolate_periodic(table: &[f32; SIN_TABLE_SIZE], angle: f32) -> f32 {
    let position = angle * (SIN_TABLE_SIZE_F32 / WWMATH_TWO_PI);
    let lower = floor_f32(position);
    let fraction = position - lower;
    // Use floating-point modulo so very large finite angles do not overflow an integer cast.
    let wrapped = nonnegative_table_position_as_usize(lower.rem_euclid(SIN_TABLE_SIZE_F32));
    let next = (wrapped + 1) & (SIN_TABLE_SIZE - 1);
    (1.0 - fraction) * table[wrapped] + fraction * table[next]
}

/// Fast table-interpolated sine.
#[must_use]
pub fn fast_sin_f32(value: f32) -> f32 {
    if !value.is_finite() {
        return sin_f32(value);
    }
    interpolate_periodic(&tables().sin, value)
}

/// Fast table-interpolated cosine.
#[must_use]
pub fn fast_cos_f32(value: f32) -> f32 {
    fast_sin_f32(value + WWMATH_HALF_PI)
}

/// Fast reciprocal sine. The retail implementation currently divides by `Fast_Sin`.
#[must_use]
pub fn fast_inverse_sin_f32(value: f32) -> f32 {
    1.0 / fast_sin_f32(value)
}

/// Fast reciprocal cosine. The retail implementation currently divides by `Fast_Cos`.
#[must_use]
pub fn fast_inverse_cos_f32(value: f32) -> f32 {
    1.0 / fast_cos_f32(value)
}

/// Initializes and warms all `WWMath` fast lookup tables.
pub fn initialize_fast_math_tables() {
    let _ = tables();
}

/// Returns interpolated fast-table values at a fixed angle sample for diagnostics.
#[must_use]
pub fn fast_table_sample(index: usize) -> Option<(f32, f32)> {
    let tables = tables();
    let index = index % SIN_TABLE_SIZE;
    Some((tables.sin[index], tables.inverse_sin[index]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_clamp_wrap_and_angle_normalization_match_wwmath() {
        assert_eq!(clamp_f32(2.0, 0.0, 1.0), 1.0);
        assert_eq!(clamp_i32(-3, 0, 5), 0);
        assert_eq!(wrap_f32(1.25, 0.0, 1.0), 0.25);
        assert!((normalize_angle(WWMATH_PI + 0.1) + WWMATH_PI - 0.1).abs() < 1.0e-5);
        assert!(is_power_of_two(1024));
        assert!(!is_power_of_two(0));
        assert!(fast_is_float_positive(0.0));
        assert!(!fast_is_float_positive(-0.0));
    }

    #[test]
    fn fast_lookup_tables_track_the_deterministic_scalar_functions() {
        initialize_fast_math_tables();
        for angle in [-6.0, -1.2, -0.4, 0.0, 0.3, 1.4, 5.8] {
            assert!((fast_sin_f32(angle) - sin_f32(angle)).abs() < 0.00002);
            assert!((fast_cos_f32(angle) - cos_f32(angle)).abs() < 0.00002);
        }
        for value in [-0.9, -0.5, 0.0, 0.5, 0.9] {
            assert!((fast_asin_f32(value) - asin_f32(value)).abs() < 0.00002);
            assert!((fast_acos_f32(value) - acos_f32(value)).abs() < 0.00002);
        }
    }

    #[test]
    fn float_bit_cast_and_lerp_have_expected_values() {
        assert_eq!(float_as_int(1.0), i32::from_ne_bytes(1.0_f32.to_bits().to_ne_bytes()));
        assert_eq!(float_to_int_chop(-1.9), -1);
        assert_eq!(float_to_int_floor(-1.1), -2);
        assert_eq!(lerp_f32(2.0, 6.0, 0.25), 3.0);
        assert_eq!(inverse_lerp_f32(2.0, 6.0, 3.0), 0.25);
    }
}
