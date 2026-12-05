use super::{CameraUniform, RendererConfig};

#[test]
fn test_renderer_config_default() {
    let config = RendererConfig::default();
    assert!(config.high_performance);
    assert!(config.prefer_mailbox);
}

#[test]
fn test_camera_uniform_default() {
    let uniform = CameraUniform::new();
    assert_eq!(uniform.view_position, [0.0, 0.0, 0.0, 1.0]);
}
