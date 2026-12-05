//! Recursive validation for parsed `.wnd` definitions.
use super::{WindowDefinition, WndError};
use std::collections::BTreeSet;

pub(super) fn validate_unique_names(windows: &[WindowDefinition]) -> Result<(), WndError> {
    fn visit(
        windows: &[WindowDefinition],
        names: &mut BTreeSet<String>,
    ) -> Result<(), WndError> {
        for window in windows {
            let normalized = window.name.to_ascii_uppercase();
            if !window.name.is_empty() && !names.insert(normalized) {
                return Err(WndError::DuplicateName(window.name.clone()));
            }
            visit(&window.children, names)?;
        }
        Ok(())
    }

    visit(windows, &mut BTreeSet::new())
}
