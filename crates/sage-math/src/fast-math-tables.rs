//! Fast lookup-table initialization and interpolation for `WWMath`.

use std::sync::OnceLock;

use super::{
    abs_f32, acos_f32, asin_f32, floor_f32, sin_f32, ARC_TABLE_SIZE, SIN_TABLE_SIZE,
    WWMATH_HALF_PI, WWMATH_TWO_PI,
};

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
