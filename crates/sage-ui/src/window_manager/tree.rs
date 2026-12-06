//! Tree construction, layout lifetimes, destruction, and rendering traversal.

use super::{
    Gadget, GameWindow, GwmMessage, LayoutCallbackPhase, LayoutDefaults, LayoutScript,
    WindowBounds, WindowCallbackDispatcher, WindowCallbackResult, WindowDefinition, WindowId,
    WindowLayout, WindowLayoutId, WindowManager, WindowManagerError, WindowStatus,
    WindowSystemMessage,
};

impl WindowManager {
    /// Loads one parsed layout and creates all of its windows.
    ///
    /// Roots and children are linked at the head of their respective lists,
    /// matching the manager's topmost-first ownership order. The layout init
    /// callback runs after every window's Created notification.
    pub fn load_layout<D: WindowCallbackDispatcher>(
        &mut self,
        script: &LayoutScript,
        dispatcher: &mut D,
    ) -> WindowLayoutId {
        let layout_id = self.allocate_layout_id();
        self.layouts.insert(
            layout_id,
            WindowLayout {
                roots: Vec::new(),
                defaults: script.defaults.clone(),
                update: script.update.clone(),
                shutdown: script.shutdown.clone(),
            },
        );

        let mut roots = Vec::with_capacity(script.windows.len());
        for definition in &script.windows {
            roots.push(self.create_definition(definition, None, layout_id, dispatcher));
        }
        if let Some(layout) = self.layouts.get_mut(&layout_id) {
            layout.roots = roots;
        }

        Self::dispatch_layout(
            layout_id,
            &script.init,
            LayoutCallbackPhase::Initialize,
            dispatcher,
        );
        layout_id
    }

    /// Returns the parsed defaults owned by a loaded layout.
    #[must_use]
    pub fn layout_defaults(&self, layout: WindowLayoutId) -> Option<&LayoutDefaults> {
        self.layouts.get(&layout).map(|entry| &entry.defaults)
    }

    /// Returns the root windows in file order for a loaded layout.
    #[must_use]
    pub fn layout_roots(&self, layout: WindowLayoutId) -> Option<&[WindowId]> {
        self.layouts
            .get(&layout)
            .map(|entry| entry.roots.as_slice())
    }

    /// Returns a live window by identity.
    #[must_use]
    pub fn window(&self, id: WindowId) -> Option<&GameWindow> {
        self.windows.get(&id)
    }

    /// Returns active root windows in front-to-back z-order.
    #[must_use]
    pub fn roots(&self) -> &[WindowId] {
        &self.roots
    }

    /// Finds the topmost window with this case-insensitive WND name.
    #[must_use]
    pub fn find_window(&self, name: &str) -> Option<WindowId> {
        self.roots
            .iter()
            .find_map(|root| self.find_named_in_subtree(*root, name))
    }

    /// Returns absolute screen-space bounds, accumulating parent-relative offsets.
    #[must_use]
    pub fn bounds(&self, id: WindowId) -> Option<WindowBounds> {
        let window = self.windows.get(&id)?;
        let mut x = window.definition.rect.x;
        let mut y = window.definition.rect.y;
        let mut parent = window.parent;
        while let Some(parent_id) = parent {
            let ancestor = self.windows.get(&parent_id)?;
            x = x.saturating_add(ancestor.definition.rect.x);
            y = y.saturating_add(ancestor.definition.rect.y);
            parent = ancestor.parent;
        }
        Some(WindowBounds {
            x,
            y,
            width: window.definition.rect.width,
            height: window.definition.rect.height,
        })
    }

    /// Hides or shows a window. Hiding clears interaction state held by descendants.
    ///
    /// # Errors
    ///
    /// Returns [`WindowManagerError::UnknownWindow`] if `id` is not owned by this manager.
    ///
    /// # Panics
    ///
    /// Does not panic: the existence check above guarantees the `expect` lookups succeed.
    pub fn set_hidden(&mut self, id: WindowId, hidden: bool) -> Result<(), WindowManagerError> {
        if !self.windows.contains_key(&id) {
            return Err(WindowManagerError::UnknownWindow(id));
        }
        if hidden {
            self.clear_interaction_state_in_subtree(id);
            self.windows
                .get_mut(&id)
                .expect("window existence checked")
                .definition
                .status
                .insert(WindowStatus::HIDDEN);
        } else {
            self.windows
                .get_mut(&id)
                .expect("window existence checked")
                .definition
                .status
                .remove(WindowStatus::HIDDEN);
        }
        Ok(())
    }

    /// Enables or disables a window and all descendants, as winEnable does.
    ///
    /// # Errors
    ///
    /// Returns [`WindowManagerError::UnknownWindow`] if `id` is not owned by this manager.
    pub fn set_enabled(&mut self, id: WindowId, enabled: bool) -> Result<(), WindowManagerError> {
        if !self.windows.contains_key(&id) {
            return Err(WindowManagerError::UnknownWindow(id));
        }
        self.set_enabled_subtree(id, enabled);
        Ok(())
    }

    /// Returns whether the window and every ancestor are enabled.
    #[must_use]
    pub fn is_enabled(&self, id: WindowId) -> bool {
        let mut current = Some(id);
        while let Some(window_id) = current {
            let Some(window) = self.windows.get(&window_id) else {
                return false;
            };
            if !window.definition.status.contains(WindowStatus::ENABLED)
                || window.definition.status.contains(WindowStatus::DESTROYED)
            {
                return false;
            }
            current = window.parent;
        }
        true
    }

    /// Returns whether the window or any ancestor is hidden or destroyed.
    #[must_use]
    pub fn is_hidden(&self, id: WindowId) -> bool {
        let mut current = Some(id);
        while let Some(window_id) = current {
            let Some(window) = self.windows.get(&window_id) else {
                return true;
            };
            if window
                .definition
                .status
                .intersects(WindowStatus::HIDDEN | WindowStatus::DESTROYED)
            {
                return true;
            }
            current = window.parent;
        }
        false
    }

    /// Marks a window and all descendants for deferred destruction.
    ///
    /// The tree is immediately unlinked so it cannot receive more input. Update
    /// later sends Destroying callbacks and releases the owned allocations.
    ///
    /// # Errors
    ///
    /// Returns [`WindowManagerError::UnknownWindow`] if `id` is not owned by this manager.
    pub fn destroy_window(&mut self, id: WindowId) -> Result<(), WindowManagerError> {
        if !self.windows.contains_key(&id) {
            return Err(WindowManagerError::UnknownWindow(id));
        }
        self.destroy_subtree(id);
        Ok(())
    }

    /// Unloads a layout, dispatches its shutdown callback, and queues all its roots.
    ///
    /// # Errors
    ///
    /// Returns [`WindowManagerError::UnknownLayout`] if `layout_id` is not loaded.
    pub fn destroy_layout<D: WindowCallbackDispatcher>(
        &mut self,
        layout_id: WindowLayoutId,
        dispatcher: &mut D,
    ) -> Result<(), WindowManagerError> {
        let layout = self
            .layouts
            .remove(&layout_id)
            .ok_or(WindowManagerError::UnknownLayout(layout_id))?;
        Self::dispatch_layout(
            layout_id,
            &layout.shutdown,
            LayoutCallbackPhase::Shutdown,
            dispatcher,
        );
        for root in layout.roots {
            if self.windows.contains_key(&root) {
                self.destroy_subtree(root);
            }
        }
        Ok(())
    }

    /// Destroys every loaded layout and active window.
    pub fn destroy_all<D: WindowCallbackDispatcher>(&mut self, dispatcher: &mut D) {
        let layouts = std::mem::take(&mut self.layouts);
        for (id, layout) in layouts {
            Self::dispatch_layout(
                id,
                &layout.shutdown,
                LayoutCallbackPhase::Shutdown,
                dispatcher,
            );
        }
        let roots = self.roots.clone();
        for root in roots {
            if self.windows.contains_key(&root) {
                self.destroy_subtree(root);
            }
        }
        self.update(dispatcher);
    }

    /// Processes deferred destruction, then invokes each loaded layout's update callback.
    pub fn update<D: WindowCallbackDispatcher>(&mut self, dispatcher: &mut D) {
        while let Some(id) = self.destroy_queue.pop_front() {
            if let Some(window) = self.windows.get(&id) {
                let callback = window.definition.callbacks.system.clone();
                self.dispatch_system(id, &callback, WindowSystemMessage::Destroying, dispatcher);
                // Upstream `processDestroyList`: send GWM_DESTROY before freeing.
                self.send_system_message(id, GwmMessage::Destroy, 0, 0, dispatcher);
            }
            self.windows.remove(&id);
        }

        let callbacks: Vec<_> = self
            .layouts
            .iter()
            .map(|(id, layout)| (*id, layout.update.clone()))
            .collect();
        for (id, callback) in callbacks {
            Self::dispatch_layout(id, &callback, LayoutCallbackPhase::Update, dispatcher);
        }
    }

    /// Returns window identities in draw-callback order.
    ///
    /// Roots and children draw back-to-front. Root BELOW windows draw first,
    /// ordinary windows second, and ABOVE windows last. A `SEE_THRU` window skips
    /// its own draw callback but does not suppress its children.
    #[must_use]
    pub fn draw_order(&self) -> Vec<WindowId> {
        let mut result = Vec::new();
        for layer in 0..3 {
            for root in self.roots.iter().rev() {
                let Some(window) = self.windows.get(root) else {
                    continue;
                };
                let status = window.definition.status;
                let selected = match layer {
                    0 => status.contains(WindowStatus::BELOW),
                    1 => !status.intersects(WindowStatus::BELOW | WindowStatus::ABOVE),
                    _ => status.contains(WindowStatus::ABOVE),
                };
                if selected {
                    self.collect_draw_subtree(*root, &mut result);
                }
            }
        }
        result
    }

    /// Invokes draw callbacks in draw-order sequence.
    pub fn draw<D: WindowCallbackDispatcher>(&self, dispatcher: &mut D) {
        for id in self.draw_order() {
            if let Some(window) = self.windows.get(&id) {
                let callback = window.definition.callbacks.draw.as_str();
                if !callback.is_empty() {
                    dispatcher.draw(id, callback);
                }
            }
        }
    }

    fn allocate_window_id(&mut self) -> WindowId {
        self.next_window_id = self
            .next_window_id
            .checked_add(1)
            .expect("window id overflow");
        WindowId(self.next_window_id)
    }

    fn allocate_layout_id(&mut self) -> WindowLayoutId {
        self.next_layout_id = self
            .next_layout_id
            .checked_add(1)
            .expect("layout id overflow");
        WindowLayoutId(self.next_layout_id)
    }

    fn create_definition<D: WindowCallbackDispatcher>(
        &mut self,
        definition: &WindowDefinition,
        parent: Option<WindowId>,
        layout: WindowLayoutId,
        dispatcher: &mut D,
    ) -> WindowId {
        let id = self.allocate_window_id();
        let mut runtime_definition = definition.clone();
        runtime_definition.children.clear();
        self.windows.insert(
            id,
            GameWindow {
                id,
                parent,
                children: Vec::new(),
                layout,
                gadget: Gadget::from_definition(definition),
                definition: runtime_definition,
            },
        );
        if let Some(parent_id) = parent {
            if let Some(parent) = self.windows.get_mut(&parent_id) {
                parent.children.insert(0, id);
            }
        } else {
            self.roots.insert(0, id);
        }

        let callback = self.windows[&id].definition.callbacks.system.clone();
        self.dispatch_system(id, &callback, WindowSystemMessage::Created, dispatcher);
        // Upstream `winCreate`: send GWM_CREATE through the system function.
        self.send_system_message(id, GwmMessage::Create, 0, 0, dispatcher);

        for child in &definition.children {
            self.create_definition(child, Some(id), layout, dispatcher);
        }
        id
    }

    pub(super) fn dispatch_system<D: WindowCallbackDispatcher>(
        &self,
        id: WindowId,
        callback: &str,
        message: WindowSystemMessage,
        dispatcher: &mut D,
    ) -> WindowCallbackResult {
        if callback.is_empty() {
            return WindowCallbackResult::Ignored;
        }
        if let Some(window) = self.windows.get(&id) {
            if window.definition.status.contains(WindowStatus::DESTROYED)
                && message != WindowSystemMessage::Destroying
            {
                return WindowCallbackResult::Ignored;
            }
            dispatcher.system(id, callback, message)
        } else {
            WindowCallbackResult::Ignored
        }
    }

    fn dispatch_layout<D: WindowCallbackDispatcher>(
        id: WindowLayoutId,
        callback: &str,
        phase: LayoutCallbackPhase,
        dispatcher: &mut D,
    ) {
        if !callback.is_empty() && !callback.eq_ignore_ascii_case("[none]") {
            dispatcher.layout(id, callback, phase);
        }
    }

    fn find_named_in_subtree(&self, id: WindowId, name: &str) -> Option<WindowId> {
        let window = self.windows.get(&id)?;
        if window.definition.name.eq_ignore_ascii_case(name) {
            return Some(id);
        }
        window
            .children
            .iter()
            .find_map(|child| self.find_named_in_subtree(*child, name))
    }

    fn set_enabled_subtree(&mut self, id: WindowId, enabled: bool) {
        let children = if let Some(window) = self.windows.get_mut(&id) {
            if enabled {
                window.definition.status.insert(WindowStatus::ENABLED);
            } else {
                window.definition.status.remove(WindowStatus::ENABLED);
            }
            window.children.clone()
        } else {
            Vec::new()
        };
        for child in children {
            self.set_enabled_subtree(child, enabled);
        }
    }

    fn clear_interaction_state_in_subtree(&mut self, root: WindowId) {
        let mut stack = vec![root];
        let mut subtree = Vec::new();
        while let Some(id) = stack.pop() {
            subtree.push(id);
            if let Some(window) = self.windows.get(&id) {
                stack.extend(window.children.iter().copied());
            }
        }
        self.keyboard_focus = self.keyboard_focus.filter(|id| !subtree.contains(id));
        self.mouse_capture = self.mouse_capture.filter(|id| !subtree.contains(id));
        if self.grab_window.is_some_and(|id| subtree.contains(&id)) {
            self.grab_window = None;
            self.grab_button = None;
        }
        self.mouse_region = self.mouse_region.filter(|id| !subtree.contains(id));
        self.modal_stack.retain(|id| !subtree.contains(id));
        self.tab_order.retain(|id| !subtree.contains(id));
    }

    fn destroy_subtree(&mut self, id: WindowId) {
        let children = self
            .windows
            .get(&id)
            .map_or_else(Vec::new, |window| window.children.clone());
        for child in children {
            self.destroy_subtree(child);
        }
        self.clear_interaction_state_in_subtree(id);
        let (parent_id, layout_id) = {
            let Some(window) = self.windows.get_mut(&id) else {
                return;
            };
            if window.definition.status.contains(WindowStatus::DESTROYED) {
                return;
            }
            window.definition.status.insert(WindowStatus::DESTROYED);
            (window.parent, window.layout)
        };
        if let Some(parent_id) = parent_id {
            if let Some(parent) = self.windows.get_mut(&parent_id) {
                parent.children.retain(|child| *child != id);
            }
        } else {
            self.roots.retain(|root| *root != id);
            if let Some(layout) = self.layouts.get_mut(&layout_id) {
                layout.roots.retain(|root| *root != id);
            }
        }
        self.destroy_queue.push_back(id);
    }

    fn collect_draw_subtree(&self, id: WindowId, result: &mut Vec<WindowId>) {
        let Some(window) = self.windows.get(&id) else {
            return;
        };
        if window
            .definition
            .status
            .intersects(WindowStatus::HIDDEN | WindowStatus::DESTROYED)
        {
            return;
        }
        if !window.definition.status.contains(WindowStatus::SEE_THRU) {
            result.push(id);
        }
        for child in window.children.iter().rev() {
            self.collect_draw_subtree(*child, result);
        }
    }
}
