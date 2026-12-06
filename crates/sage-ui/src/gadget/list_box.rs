//! Scroll-list state, selection, and navigation.

use std::collections::BTreeSet;

mod columns;
pub use columns::ListBoxCell;

use crate::window_manager::{WindowBounds, WindowPoint};

use super::{Gadget, GadgetBehavior, GadgetError, GadgetMessage};

/// Configuration for a scroll-list gadget.
// Each flag mirrors one independent upstream ListBox setting.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListBoxConfig {
    /// Maximum number of rows retained by the list.
    pub max_entries: usize,
    /// Number of rows visible in the control at once.
    pub visible_rows: usize,
    /// Height of one row in display pixels.
    pub row_height: i32,
    /// Scroll to the newest row when an item is added.
    pub auto_scroll: bool,
    /// Remove the oldest row when the list reaches capacity.
    pub auto_purge: bool,
    /// Allow more than one selected row.
    pub multi_select: bool,
    /// Prevent users from clearing the final selection.
    pub force_select: bool,
}

impl Default for ListBoxConfig {
    fn default() -> Self {
        Self {
            max_entries: 256,
            visible_rows: 10,
            row_height: 20,
            auto_scroll: false,
            auto_purge: false,
            multi_select: false,
            force_select: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListBoxState {
    items: Vec<String>,
    cells: Vec<Vec<Option<ListBoxCell>>>,
    column_width_percentages: Vec<u32>,
    selected: BTreeSet<usize>,
    scroll_offset: usize,
    config: ListBoxConfig,
}

impl Default for ListBoxState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            cells: Vec::new(),
            column_width_percentages: vec![100],
            selected: BTreeSet::new(),
            scroll_offset: 0,
            config: ListBoxConfig::default(),
        }
    }
}

impl ListBoxState {
    fn ensure_visible(&mut self, index: usize) {
        if index < self.scroll_offset {
            self.scroll_offset = index;
        } else if index >= self.scroll_offset.saturating_add(self.config.visible_rows) {
            self.scroll_offset = index
                .saturating_add(1)
                .saturating_sub(self.config.visible_rows);
        }
    }

    fn select(&mut self, index: Option<usize>, additive: bool) -> bool {
        if let Some(index) = index {
            if index >= self.items.len() {
                return false;
            }
        }
        let before = self.selected.clone();
        match index {
            None => {
                if !self.config.force_select {
                    self.selected.clear();
                }
            }
            Some(index) if additive && self.selected.contains(&index) => {
                if !self.config.force_select || self.selected.len() > 1 {
                    self.selected.remove(&index);
                }
            }
            Some(index) if self.config.multi_select && additive => {
                if self.selected.contains(&index) {
                    if !self.config.force_select || self.selected.len() > 1 {
                        self.selected.remove(&index);
                    }
                } else {
                    self.selected.insert(index);
                }
            }
            Some(index) => {
                self.selected.clear();
                self.selected.insert(index);
            }
        }
        if let Some(index) = index {
            self.ensure_visible(index);
        }
        before != self.selected
    }

    fn selected_index(&self) -> Option<usize> {
        self.selected.first().copied()
    }

    fn pointer_row(&self, point: WindowPoint, bounds: WindowBounds) -> Option<usize> {
        if !bounds.contains(point) || self.config.row_height <= 0 {
            return None;
        }
        let local_y = point.y.saturating_sub(bounds.y);
        let row = usize::try_from(local_y / self.config.row_height).ok()?;
        let index = self.scroll_offset.checked_add(row)?;
        (index < self.items.len()).then_some(index)
    }

    fn move_selection(&mut self, delta: isize) -> bool {
        if self.items.is_empty() {
            return false;
        }
        let next = match self.selected_index() {
            None => 0,
            Some(current) => current
                .saturating_add_signed(delta)
                .min(self.items.len() - 1),
        };
        self.select(Some(next), false)
    }
}

impl Gadget {
    /// Returns all text rows held by the list box.
    #[must_use]
    pub fn list_box_items(&self) -> Option<&[String]> {
        match &self.behavior {
            GadgetBehavior::ListBox(state) => Some(&state.items),
            _ => None,
        }
    }

    /// Returns the current list-box configuration.
    #[must_use]
    pub fn list_box_config(&self) -> Option<ListBoxConfig> {
        match &self.behavior {
            GadgetBehavior::ListBox(state) => Some(state.config),
            _ => None,
        }
    }

    /// Configures capacity, row geometry, scrolling, and selection policy.
    ///
    /// # Errors
    ///
    /// Returns `GadgetError::WrongType` when this is not a list box,
    /// or `GadgetError::InvalidListBoxConfig` for invalid dimensions/capacity.
    pub fn set_list_box_config(&mut self, config: ListBoxConfig) -> Result<(), GadgetError> {
        if config.max_entries == 0 || config.visible_rows == 0 || config.row_height <= 0 {
            return Err(GadgetError::InvalidListBoxConfig);
        }
        match &mut self.behavior {
            GadgetBehavior::ListBox(state) => {
                if config.max_entries < state.items.len() {
                    return Err(GadgetError::InvalidListBoxConfig);
                }
                state.config = config;
                if let Some(index) = state.selected_index() {
                    state.ensure_visible(index);
                }
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Appends one text row and returns its index.
    ///
    /// When configured capacity is full, the oldest row is discarded only when
    /// auto-purge is enabled.
    ///
    /// # Errors
    ///
    /// Returns `GadgetError::WrongType` when this is not a list box, or
    /// `GadgetError::ListBoxFull` when capacity is exhausted without auto-purge.
    pub fn add_list_box_item(&mut self, item: impl Into<String>) -> Result<usize, GadgetError> {
        let GadgetBehavior::ListBox(state) = &mut self.behavior else {
            return Err(GadgetError::WrongType);
        };
        if state.items.len() >= state.config.max_entries {
            if !state.config.auto_purge {
                return Err(GadgetError::ListBoxFull);
            }
            state.items.remove(0);
            state.cells.remove(0);
            state.selected = state
                .selected
                .iter()
                .filter_map(|index| index.checked_sub(1))
                .collect();
            state.scroll_offset = state.scroll_offset.saturating_sub(1);
        }
        let item = item.into();
        state.items.push(item.clone());
        let mut cells = vec![None; state.column_width_percentages.len()];
        cells[0] = Some(ListBoxCell {
            text: item,
            color: None,
        });
        state.cells.push(cells);
        let index = state.items.len() - 1;
        if state.config.auto_scroll {
            state.ensure_visible(index);
        }
        Ok(index)
    }

    /// Removes a row and returns its text.
    ///
    /// # Errors
    ///
    /// Returns `GadgetError::WrongType` when this is not a list box, or
    /// `GadgetError::InvalidListBoxIndex` when the index is out of range.
    pub fn remove_list_box_item(&mut self, index: usize) -> Result<String, GadgetError> {
        let GadgetBehavior::ListBox(state) = &mut self.behavior else {
            return Err(GadgetError::WrongType);
        };
        if index >= state.items.len() {
            return Err(GadgetError::InvalidListBoxIndex(index));
        }
        let removed = state.items.remove(index);
        state.cells.remove(index);
        state.selected = state
            .selected
            .iter()
            .filter_map(|selected| match selected.cmp(&index) {
                std::cmp::Ordering::Equal => None,
                std::cmp::Ordering::Greater => Some(selected - 1),
                std::cmp::Ordering::Less => Some(*selected),
            })
            .collect();
        state.scroll_offset = state.scroll_offset.min(state.items.len().saturating_sub(1));
        Ok(removed)
    }

    /// Removes all rows and clears selection and scrolling state.
    ///
    /// # Errors
    ///
    /// Returns `GadgetError::WrongType` when this is not a list box.
    pub fn clear_list_box(&mut self) -> Result<(), GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::ListBox(state) => {
                state.items.clear();
                state.cells.clear();
                state.selected.clear();
                state.scroll_offset = 0;
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Sets the selected row. Additive selection toggles rows in multi-select mode.
    ///
    /// # Errors
    ///
    /// Returns `GadgetError::WrongType` when this is not a list box, or
    /// `GadgetError::InvalidListBoxIndex` when the index is out of range.
    pub fn select_list_box_item(
        &mut self,
        index: Option<usize>,
        additive: bool,
    ) -> Result<bool, GadgetError> {
        let GadgetBehavior::ListBox(state) = &mut self.behavior else {
            return Err(GadgetError::WrongType);
        };
        if let Some(index) = index {
            if index >= state.items.len() {
                return Err(GadgetError::InvalidListBoxIndex(index));
            }
        }
        Ok(state.select(index, additive))
    }

    /// Returns selected row indices in ascending order.
    #[must_use]
    pub fn list_box_selection(&self) -> Option<Vec<usize>> {
        match &self.behavior {
            GadgetBehavior::ListBox(state) => Some(state.selected.iter().copied().collect()),
            _ => None,
        }
    }

    /// Returns the first selected row, if any.
    #[must_use]
    pub fn list_box_selected_index(&self) -> Option<usize> {
        match &self.behavior {
            GadgetBehavior::ListBox(state) => state.selected_index(),
            _ => None,
        }
    }

    /// Returns the first visible row index.
    #[must_use]
    pub fn list_box_scroll_offset(&self) -> Option<usize> {
        match &self.behavior {
            GadgetBehavior::ListBox(state) => Some(state.scroll_offset),
            _ => None,
        }
    }

    /// Changes the first visible row, clamped to the list bounds.
    ///
    /// # Errors
    ///
    /// Returns `GadgetError::WrongType` when this is not a list box.
    pub fn set_list_box_scroll_offset(&mut self, offset: usize) -> Result<(), GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::ListBox(state) => {
                state.scroll_offset =
                    offset.min(state.items.len().saturating_sub(state.config.visible_rows));
                Ok(())
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Scrolls the list by signed wheel steps; positive values move toward the first row.
    ///
    /// Returns a notification only when the visible row actually changes.
    pub(super) fn list_box_wheel(&mut self, delta: i32) -> Option<Vec<GadgetMessage>> {
        let GadgetBehavior::ListBox(state) = &mut self.behavior else {
            return None;
        };
        if delta == 0 {
            return Some(Vec::new());
        }
        let previous = state.scroll_offset;
        let maximum = state.items.len().saturating_sub(state.config.visible_rows);
        let steps = usize::try_from(delta.unsigned_abs()).unwrap_or(usize::MAX);
        state.scroll_offset = if delta > 0 {
            state.scroll_offset.saturating_sub(steps)
        } else {
            state.scroll_offset.saturating_add(steps).min(maximum)
        };
        Some(if state.scroll_offset == previous {
            Vec::new()
        } else {
            vec![GadgetMessage::ListScrolled {
                offset: state.scroll_offset,
            }]
        })
    }

    pub(super) fn list_box_pointer_up(
        &mut self,
        position: WindowPoint,
        bounds: WindowBounds,
    ) -> Option<Vec<GadgetMessage>> {
        let GadgetBehavior::ListBox(state) = &mut self.behavior else {
            return None;
        };
        let Some(index) = state.pointer_row(position, bounds) else {
            return Some(Vec::new());
        };
        Some(if state.select(Some(index), true) {
            vec![GadgetMessage::ListSelectionChanged]
        } else {
            Vec::new()
        })
    }

    pub(super) fn list_box_key(
        &mut self,
        key: super::input::GadgetKey,
        key_state: super::input::GadgetKeyState,
    ) -> Option<Vec<GadgetMessage>> {
        let GadgetBehavior::ListBox(state) = &mut self.behavior else {
            return None;
        };
        match (key, key_state) {
            (super::input::GadgetKey::MoveUp, super::input::GadgetKeyState::Down) => {
                Some(if state.move_selection(-1) {
                    vec![GadgetMessage::ListSelectionChanged]
                } else {
                    Vec::new()
                })
            }
            (super::input::GadgetKey::MoveDown, super::input::GadgetKeyState::Down) => {
                Some(if state.move_selection(1) {
                    vec![GadgetMessage::ListSelectionChanged]
                } else {
                    Vec::new()
                })
            }
            (super::input::GadgetKey::Activate, super::input::GadgetKeyState::Up) => {
                Some(state.selected_index().map_or_else(Vec::new, |index| {
                    vec![GadgetMessage::ListDoubleClicked { index }]
                }))
            }
            (super::input::GadgetKey::Backspace, _) => Some(Vec::new()),
            _ => None,
        }
    }
}
