//! Tests for W3D mesh buffer limits.

use super::vertex::{MAX_SKIN_BONES, MAX_W3D_TEXTURE_STAGES, validate_w3d_texture_stage_count};

#[test]
fn pinned_ww3d2_limits_are_preserved() {
    assert_eq!(MAX_SKIN_BONES, 128);
    assert_eq!(MAX_W3D_TEXTURE_STAGES, 2);
    assert!(validate_w3d_texture_stage_count(2).is_ok());
    assert!(validate_w3d_texture_stage_count(3).is_err());
}
