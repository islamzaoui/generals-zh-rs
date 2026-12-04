//! `WWMath` matrix and quaternion compatibility types.
//!
//! The public module path re-exports the implementations from focused modules.

#[path = "matrix3d.rs"]
mod matrix3d;
#[path = "matrix3x3.rs"]
mod matrix3x3;
#[path = "quaternion.rs"]
mod quaternion;

pub use matrix3d::Matrix3D;
pub use matrix3x3::Matrix3x3;
pub use quaternion::Quaternion;

#[cfg(test)]
#[path = "matrix-quaternion-tests.rs"]
mod tests;
