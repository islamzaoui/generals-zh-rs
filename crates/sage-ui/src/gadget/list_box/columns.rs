//! Multi-column list-box cell data and layout.

use super::super::{Gadget, GadgetBehavior, GadgetError};
use crate::window_style::ColorRgba;

/// One independently formatted text cell in a retained list-box row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListBoxCell {
    /// Text displayed in the cell.
    pub text: String,
    /// Optional per-cell color; absent colors inherit the list-box state color.
    pub color: Option<ColorRgba>,
}

impl Gadget {
    /// Returns percentage widths for each list-box column.
    #[must_use]
    pub fn list_box_column_widths(&self) -> Option<&[u32]> {
        match &self.behavior {
            GadgetBehavior::ListBox(state) => Some(&state.column_width_percentages),
            _ => None,
        }
    }

    /// Returns the formatted cell at a zero-based row and column.
    #[must_use]
    pub fn list_box_cell(&self, row: usize, column: usize) -> Option<&ListBoxCell> {
        match &self.behavior {
            GadgetBehavior::ListBox(state) => state.cells.get(row)?.get(column)?.as_ref(),
            _ => None,
        }
    }

    /// Sets positive column widths as percentages summing to 100.
    ///
    /// Existing cells are retained and newly configured columns start empty.
    ///
    /// # Errors
    ///
    /// Returns `InvalidListBoxConfig` for invalid percentages, or `WrongType` if this
    /// is not a list-box gadget.
    pub fn set_list_box_column_widths(&mut self, percentages: &[u32]) -> Result<(), GadgetError> {
        let total = percentages
            .iter()
            .try_fold(0_u32, |sum, width| sum.checked_add(*width));
        if percentages.is_empty()
            || percentages.len() > 16
            || percentages.contains(&0)
            || total != Some(100)
        {
            return Err(GadgetError::InvalidListBoxConfig);
        }
        let GadgetBehavior::ListBox(state) = &mut self.behavior else {
            return Err(GadgetError::WrongType);
        };
        state.column_width_percentages = percentages.to_vec();
        for row in &mut state.cells {
            row.resize(percentages.len(), None);
        }
        Ok(())
    }

    /// Replaces one text cell and its optional display color.
    ///
    /// Updating column zero also updates the legacy row-string accessor.
    ///
    /// # Errors
    ///
    /// Returns `InvalidListBoxIndex` or `InvalidListBoxColumn` for an unknown cell.
    pub fn set_list_box_cell_text(
        &mut self,
        row: usize,
        column: usize,
        text: impl Into<String>,
        color: Option<ColorRgba>,
    ) -> Result<(), GadgetError> {
        let GadgetBehavior::ListBox(state) = &mut self.behavior else {
            return Err(GadgetError::WrongType);
        };
        if row >= state.items.len() {
            return Err(GadgetError::InvalidListBoxIndex(row));
        }
        if column >= state.column_width_percentages.len() {
            return Err(GadgetError::InvalidListBoxColumn(column));
        }
        let text = text.into();
        if column == 0 {
            state.items[row].clone_from(&text);
        }
        state.cells[row][column] = Some(ListBoxCell { text, color });
        Ok(())
    }
}
