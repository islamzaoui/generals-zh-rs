//! Pose value types shared by the pose evaluator and its callers.

use glam::Mat4;
use sage_w3d::{W3dAnimation, W3dCompressedAnimation};

/// An animation stream which can be evaluated against a W3D hierarchy.
#[derive(Debug, Clone, Copy)]
pub enum W3dAnimationRef<'a> {
    /// Uncompressed, frame-indexed animation.
    Classic(&'a W3dAnimation),
    /// Time-coded or adaptive-delta compressed animation.
    Compressed(&'a W3dCompressedAnimation),
}

/// Errors raised while constructing a hierarchy pose.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PoseError {
    /// The requested sample time is not finite.
    #[error("animation time must be finite")]
    InvalidTime,
    /// Animation metadata refers to a pivot outside the supplied hierarchy.
    #[error("animation channel references pivot {0}, outside the hierarchy")]
    InvalidPivot(usize),
    /// A hierarchy pivot is invalid or cyclic.
    #[error("hierarchy contains invalid parent relationships")]
    InvalidHierarchy,
    /// A pivot fixup array does not match the hierarchy pivot count.
    #[error("pivot-fixup count does not match the hierarchy")]
    InvalidFixups,
    /// An animation contains a non-finite or zero-length quaternion.
    #[error("animation contains an invalid rotation quaternion")]
    InvalidQuaternion,
    /// A bind transform or pivot-fixup matrix contains invalid values.
    #[error("hierarchy contains a non-finite bind transform")]
    InvalidBindTransform,
}

/// One evaluated hierarchy pose.
#[derive(Debug, Clone, PartialEq)]
pub struct W3dPose {
    /// Pivot-to-world matrices, in hierarchy pivot order.
    pub world_matrices: Vec<Mat4>,
    /// Skinning matrices which transform vertices from bind pose into this pose.
    pub skinning_matrices: Vec<Mat4>,
    /// Visibility state for each pivot after applying animation visibility channels.
    pub visible: Vec<bool>,
    /// Sampled animation frame, expressed as a floating-point frame index.
    pub frame: f32,
}
