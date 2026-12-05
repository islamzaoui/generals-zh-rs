//! Bounding volumes and intersection primitives used by SAGE world/collision code.
//!
//! The public facade retains the original module paths while keeping bounds,
//! spheres, planes, and oriented boxes in focused source files.

mod bounds;
mod plane_obb;

pub use bounds::{AABox, Aabb, CenterExtentAabb, MinMaxAabb, Sphere};
pub use plane_obb::{OBBox, Obb, Plane, PlaneSide};

#[cfg(test)]
mod tests;
