/// Adapter selection and presentation preferences.
#[derive(Debug, Clone, Copy)]
pub struct RendererConfig {
    /// Prefer a high-performance GPU adapter where available.
    pub high_performance: bool,
    /// Prefer mailbox presentation when supported.
    pub prefer_mailbox: bool,
    /// Force wgpu's fallback (software) adapter, e.g. for headless testing.
    pub force_fallback_adapter: bool,
}
impl Default for RendererConfig {
    fn default() -> Self {
        Self {
            high_performance: true,
            prefer_mailbox: true,
            force_fallback_adapter: false,
        }
    }
}
