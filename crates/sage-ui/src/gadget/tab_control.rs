//! Tab-control configuration, selection, and pane geometry.

use crate::window_manager::{WindowBounds, WindowPoint};

use super::{Gadget, GadgetBehavior, GadgetError, GadgetMessage};

/// Maximum pane count supported by the upstream tab control.
pub const MAX_TAB_PANES: usize = 8;

/// Horizontal or vertical alignment of the tab strip.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TabOrientation {
    /// Center the complete tab strip in the available axis.
    #[default]
    Center,
    /// Align the strip to the leading edge.
    Leading,
    /// Align the strip to the trailing edge.
    Trailing,
}

/// Edge on which the tab strip is displayed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TabEdge {
    /// Display tabs along the top edge.
    #[default]
    Top,
    /// Display tabs along the right edge.
    Right,
    /// Display tabs along the left edge.
    Left,
    /// Display tabs along the bottom edge.
    Bottom,
}

/// Layout configuration for a tab control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabControlConfig {
    /// Alignment of the strip along its major axis.
    pub orientation: TabOrientation,
    /// Edge containing the tabs.
    pub edge: TabEdge,
    /// Width of one tab in display pixels.
    pub tab_width: i32,
    /// Height of one tab in display pixels.
    pub tab_height: i32,
    /// Number of active pane slots, at most eight.
    pub tab_count: usize,
    /// Inset between the tab control bounds and pane/tab geometry.
    pub pane_border: i32,
}

impl Default for TabControlConfig {
    fn default() -> Self {
        Self {
            orientation: TabOrientation::Center,
            edge: TabEdge::Top,
            tab_width: 64,
            tab_height: 24,
            tab_count: 0,
            pane_border: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TabControlState {
    config: TabControlConfig,
    active_tab: usize,
    disabled: [bool; MAX_TAB_PANES],
}

impl TabControlState {
    pub(super) fn with_pane_count(pane_count: usize) -> Self {
        let count = pane_count.min(MAX_TAB_PANES);
        Self {
            config: TabControlConfig {
                tab_count: count,
                ..TabControlConfig::default()
            },
            active_tab: 0,
            disabled: [false; MAX_TAB_PANES],
        }
    }

    fn set_config(&mut self, config: TabControlConfig) -> Result<(), GadgetError> {
        if config.tab_count > MAX_TAB_PANES
            || config.tab_width <= 0
            || config.tab_height <= 0
            || config.pane_border < 0
        {
            return Err(GadgetError::InvalidTabControlConfig);
        }
        self.config = config;
        self.active_tab = if config.tab_count == 0 {
            0
        } else {
            self.active_tab.min(config.tab_count - 1)
        };
        if self.config.tab_count > 0 && self.disabled[self.active_tab] {
            if let Some(next) = self
                .disabled
                .iter()
                .take(self.config.tab_count)
                .position(|is_disabled| !*is_disabled)
            {
                self.active_tab = next;
            }
        }
        Ok(())
    }

    fn select(&mut self, index: usize) -> Result<bool, GadgetError> {
        if index >= self.config.tab_count {
            return Err(GadgetError::InvalidTabIndex(index));
        }
        if self.disabled[index] || self.active_tab == index {
            return Ok(false);
        }
        self.active_tab = index;
        Ok(true)
    }

    fn next_enabled(&self, delta: isize) -> Option<usize> {
        if self.config.tab_count == 0 {
            return None;
        }
        (0..self.config.tab_count)
            .map(|step| {
                self.active_tab
                    .saturating_add_signed(
                        delta.saturating_mul(isize::try_from(step).unwrap_or(isize::MAX)),
                    )
                    .min(self.config.tab_count.saturating_sub(1))
            })
            .find(|index| !self.disabled[*index] && *index != self.active_tab)
    }

    fn hit_index(&self, point: WindowPoint, bounds: WindowBounds) -> Option<usize> {
        let count = i32::try_from(self.config.tab_count).ok()?;
        if count == 0 {
            return None;
        }
        let border = self.config.pane_border;
        let total = match self.config.edge {
            TabEdge::Top | TabEdge::Bottom => self.config.tab_width.checked_mul(count)?,
            TabEdge::Left | TabEdge::Right => self.config.tab_height.checked_mul(count)?,
        };
        let available = match self.config.edge {
            TabEdge::Top | TabEdge::Bottom => bounds
                .width
                .saturating_sub(border.saturating_mul(2))
                .saturating_sub(total),
            TabEdge::Left | TabEdge::Right => bounds
                .height
                .saturating_sub(border.saturating_mul(2))
                .saturating_sub(total),
        };
        let offset = match self.config.orientation {
            TabOrientation::Center => available / 2,
            TabOrientation::Leading => 0,
            TabOrientation::Trailing => available,
        };
        let (region_start, along, tab_size, in_strip) = match self.config.edge {
            TabEdge::Top => (
                bounds.x.saturating_add(border).saturating_add(offset),
                point.x,
                self.config.tab_width,
                point.y >= bounds.y.saturating_add(border)
                    && point.y
                        <= bounds
                            .y
                            .saturating_add(border)
                            .saturating_add(self.config.tab_height),
            ),
            TabEdge::Bottom => (
                bounds.x.saturating_add(border).saturating_add(offset),
                point.x,
                self.config.tab_width,
                point.y
                    >= bounds
                        .y
                        .saturating_add(bounds.height)
                        .saturating_sub(border)
                        .saturating_sub(self.config.tab_height)
                    && point.y
                        <= bounds
                            .y
                            .saturating_add(bounds.height)
                            .saturating_sub(border),
            ),
            TabEdge::Right => (
                bounds.y.saturating_add(border).saturating_add(offset),
                point.y,
                self.config.tab_height,
                point.x
                    >= bounds
                        .x
                        .saturating_add(bounds.width)
                        .saturating_sub(border)
                        .saturating_sub(self.config.tab_width)
                    && point.x <= bounds.x.saturating_add(bounds.width).saturating_sub(border),
            ),
            TabEdge::Left => (
                bounds.y.saturating_add(border).saturating_add(offset),
                point.y,
                self.config.tab_height,
                point.x >= bounds.x.saturating_add(border)
                    && point.x
                        <= bounds
                            .x
                            .saturating_add(border)
                            .saturating_add(self.config.tab_width),
            ),
        };
        if !in_strip || tab_size <= 0 {
            return None;
        }
        let local = along.saturating_sub(region_start);
        if local < 0 || local >= tab_size.saturating_mul(count) {
            return None;
        }
        usize::try_from(local / tab_size).ok()
    }
}

impl Gadget {
    /// Returns the current tab-control layout configuration.
    #[must_use]
    pub fn tab_control_config(&self) -> Option<TabControlConfig> {
        match &self.behavior {
            GadgetBehavior::TabControl(state) => Some(state.config),
            _ => None,
        }
    }

    /// Returns the active tab index.
    #[must_use]
    pub fn active_tab(&self) -> Option<usize> {
        match &self.behavior {
            GadgetBehavior::TabControl(state)
                if state.config.tab_count > 0 && !state.disabled[state.active_tab] =>
            {
                Some(state.active_tab)
            }
            _ => None,
        }
    }

    /// Configures tab dimensions, alignment, edge, count, and pane border.
    ///
    /// # Errors
    ///
    /// Returns `WrongType` for another gadget kind or
    /// `InvalidTabControlConfig` for invalid dimensions or more than eight tabs.
    pub fn set_tab_control_config(&mut self, config: TabControlConfig) -> Result<(), GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::TabControl(state) => state.set_config(config),
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Enables or disables one tab without changing its pane contents.
    ///
    /// # Errors
    ///
    /// Returns `WrongType` for another gadget kind or `InvalidTabIndex` for an
    /// index outside the configured tab count.
    pub fn set_tab_disabled(&mut self, index: usize, disabled: bool) -> Result<bool, GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::TabControl(state) => {
                if index >= state.config.tab_count {
                    return Err(GadgetError::InvalidTabIndex(index));
                }
                let changed = state.disabled[index] != disabled;
                state.disabled[index] = disabled;
                if disabled && state.active_tab == index {
                    if let Some(next) = state
                        .disabled
                        .iter()
                        .take(state.config.tab_count)
                        .position(|is_disabled| !*is_disabled)
                    {
                        state.active_tab = next;
                    }
                }
                Ok(changed)
            }
            _ => Err(GadgetError::WrongType),
        }
    }

    /// Selects one enabled tab and returns whether the active pane changed.
    ///
    /// # Errors
    ///
    /// Returns `WrongType` for another gadget kind or `InvalidTabIndex` when the
    /// index is outside the configured tab count.
    pub fn select_tab(&mut self, index: usize) -> Result<bool, GadgetError> {
        match &mut self.behavior {
            GadgetBehavior::TabControl(state) => state.select(index),
            _ => Err(GadgetError::WrongType),
        }
    }

    pub(super) fn tab_control_pointer_down(
        &mut self,
        point: WindowPoint,
        bounds: WindowBounds,
    ) -> Option<Vec<GadgetMessage>> {
        let GadgetBehavior::TabControl(state) = &mut self.behavior else {
            return None;
        };
        let Some(index) = state.hit_index(point, bounds) else {
            return Some(Vec::new());
        };
        match state.select(index) {
            Ok(true) => Some(vec![GadgetMessage::TabChanged { index }]),
            Ok(false) | Err(_) => Some(Vec::new()),
        }
    }

    pub(super) fn tab_control_key(
        &mut self,
        key: super::input::GadgetKey,
        state: super::input::GadgetKeyState,
    ) -> Option<Vec<GadgetMessage>> {
        let GadgetBehavior::TabControl(tab) = &mut self.behavior else {
            return None;
        };
        let direction = match key {
            super::input::GadgetKey::MoveLeft | super::input::GadgetKey::MoveUp => -1,
            super::input::GadgetKey::MoveRight | super::input::GadgetKey::MoveDown => 1,
            _ => return None,
        };
        if state != super::input::GadgetKeyState::Down {
            return Some(Vec::new());
        }
        let Some(index) = tab.next_enabled(direction) else {
            return Some(Vec::new());
        };
        tab.active_tab = index;
        Some(vec![GadgetMessage::TabChanged { index }])
    }
}
