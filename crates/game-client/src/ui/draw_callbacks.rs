//! Registered dynamic WND draw callback data.

use std::collections::BTreeMap;

use sage_render::RenderError;
use sage_ui::{DrawData, MappedImageCollection, WindowBounds};

use super::{GameClientUi, UiSpriteBatch, sprites};

impl GameClientUi {
    /// Replaces the current draw data for a named WND DRAWCALLBACK.
    ///
    /// Game-side code can refresh this snapshot as simulation state changes; the
    /// retained renderer consumes it for every visible window using that callback.
    pub fn register_draw_callback(
        &mut self,
        callback: impl Into<String>,
        draw_data: Vec<DrawData>,
    ) {
        self.draw_callbacks
            .insert(callback.into().to_ascii_lowercase(), draw_data);
    }

    /// Removes a registered draw-callback snapshot.
    #[must_use]
    pub fn remove_draw_callback(&mut self, callback: &str) -> bool {
        self.draw_callbacks
            .remove(&callback.to_ascii_lowercase())
            .is_some()
    }
}

pub(super) fn append_window(
    registry: &BTreeMap<String, Vec<DrawData>>,
    callback: &str,
    batches: &mut Vec<UiSpriteBatch>,
    bounds: WindowBounds,
    images: &MappedImageCollection,
    opacity: f32,
) -> Result<(), RenderError> {
    if let Some(draw_data) = registry.get(&callback.to_ascii_lowercase()) {
        for draw in draw_data {
            sprites::push_window_draw_data(batches, bounds, draw, false, images, opacity)?;
        }
    }
    Ok(())
}
