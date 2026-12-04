//! SAGE `.wnd` UI layout parser, `GameWindow` gadget hierarchy, and `.csf` localization.

#![warn(missing_docs)]

/// UI and localization errors.
#[derive(Debug, thiserror::Error)]
pub enum UiError {
    /// Invalid `.csf` string table header.
    #[error("invalid CSF string table header")]
    InvalidCsfHeader,
}
