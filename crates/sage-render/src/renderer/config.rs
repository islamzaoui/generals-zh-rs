/// Adapter selection and presentation preferences.
#[derive(Debug, Clone, Copy)]
pub struct RendererConfig {
    /// Prefer a high-performance GPU adapter where available.
    pub high_performance: bool,
    /// Prefer mailbox presentation when supported.
    pub prefer_mailbox: bool,
}
impl Default for RendererConfig {
    fn default() -> Self {
        Self {
            high_performance: true,
            prefer_mailbox: true,
        }
    }
}
