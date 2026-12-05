//! CPU hierarchy pose evaluation for classic and compressed W3D animations.
//!
//! Channel identifiers follow the pinned WW3D2 `w3d_file.h` definitions:
//! classic X/Y/Z/XR/YR/ZR/Q are 0..=6, time-coded channels are 7..=10,
//! and adaptive-delta channels are 11..=14.

mod evaluate;
mod hierarchy;
mod sampling;
mod types;

pub use evaluate::evaluate_pose;
pub use types::{PoseError, W3dAnimationRef, W3dPose};

#[cfg(test)]
mod tests;
