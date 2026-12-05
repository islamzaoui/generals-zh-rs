//! `WWMath` matrix and quaternion compatibility types.
//!
//! The public module path re-exports the implementations from focused modules.

mod matrix3d;
mod matrix3x3;
mod quaternion;

pub use matrix3d::Matrix3D;
pub use matrix3x3::Matrix3x3;
pub use quaternion::Quaternion;

#[cfg(test)]
mod tests;
