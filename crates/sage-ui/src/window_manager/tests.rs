//! Tests for retained window ownership, lifecycle, hit-testing, and input routing.

use super::*;
use crate::{
    window_style::{WindowCallbacks, WindowStyle},
    wnd::ScreenRect,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    System(WindowId, WindowSystemMessage),
    Input(WindowId, WindowInputEvent),
    Draw(WindowId),
    Layout(WindowLayoutId, LayoutCallbackPhase),
}

#[derive(Default)]
struct Recorder {
    events: Vec<Event>,
    focus_accept: Option<WindowId>,
    input_handled: Option<WindowId>,
}

impl WindowCallbackDispatcher for Recorder {
    fn system(
        &mut self,
        window: WindowId,
        callback: &str,
        message: WindowSystemMessage,
    ) -> WindowCallbackResult {
        if callback.is_empty() {
            return WindowCallbackResult::Ignored;
        }
        self.events.push(Event::System(window, message));
        if message == WindowSystemMessage::FocusChanged(true) && self.focus_accept == Some(window) {
            WindowCallbackResult::WantsFocus(true)
        } else {
            WindowCallbackResult::Ignored
        }
    }

    fn input(
        &mut self,
        window: WindowId,
        callback: &str,
        event: WindowInputEvent,
    ) -> WindowCallbackResult {
        if callback.is_empty() {
            return WindowCallbackResult::Ignored;
        }
        self.events.push(Event::Input(window, event));
        if self.input_handled == Some(window) {
            WindowCallbackResult::Handled
        } else {
            WindowCallbackResult::Ignored
        }
    }

    fn draw(&mut self, window: WindowId, callback: &str) {
        if !callback.is_empty() {
            self.events.push(Event::Draw(window));
        }
    }

    fn layout(&mut self, layout: WindowLayoutId, callback: &str, phase: LayoutCallbackPhase) {
        if !callback.is_empty() {
            self.events.push(Event::Layout(layout, phase));
        }
    }
}

fn definition(
    name: &str,
    rect: (i32, i32, i32, i32),
    status: WindowStatus,
    children: Vec<WindowDefinition>,
) -> WindowDefinition {
    WindowDefinition {
        type_name: "USER".to_owned(),
        window_type: Some(WindowType::User),
        name: name.to_owned(),
        status,
        style: WindowStyle::USER,
        rect: ScreenRect {
            x: rect.0,
            y: rect.1,
            width: rect.2,
            height: rect.3,
            creation_width: 800,
            creation_height: 600,
        },
        text_label: String::new(),
        tooltip_label: String::new(),
        tooltip_delay: 0,
        font: None,
        text_colors: None,
        enabled_draw: Vec::new(),
        disabled_draw: Vec::new(),
        hilite_draw: Vec::new(),
        callbacks: WindowCallbacks::default(),
        children,
    }
}

fn with_callbacks(
    mut window: WindowDefinition,
    system: &str,
    input: &str,
    draw: &str,
) -> WindowDefinition {
    window.callbacks.system = system.to_owned();
    window.callbacks.input = input.to_owned();
    window.callbacks.draw = draw.to_owned();
    window
}

fn layout(windows: Vec<WindowDefinition>) -> LayoutScript {
    LayoutScript {
        version: 1,
        init: "layout_init".to_owned(),
        update: "layout_update".to_owned(),
        shutdown: "layout_shutdown".to_owned(),
        windows,
        ..LayoutScript::default()
    }
}

fn enabled() -> WindowStatus {
    WindowStatus::ACTIVE | WindowStatus::ENABLED
}

fn load_one(
    window: WindowDefinition,
    recorder: &mut Recorder,
) -> (WindowManager, WindowLayoutId, WindowId) {
    let mut manager = WindowManager::default();
    let id = manager.load_layout(&layout(vec![window]), recorder);
    let root = manager.layout_roots(id).expect("loaded roots")[0];
    (manager, id, root)
}

#[test]
fn loading_layout_builds_owned_tree_and_runs_init_after_create() {
    let child = with_callbacks(
        definition("Root:Child", (10, 12, 30, 20), enabled(), vec![]),
        "child_system",
        "",
        "",
    );
    let root = with_callbacks(
        definition("Root", (100, 50, 200, 120), enabled(), vec![child]),
        "root_system",
        "",
        "",
    );
    let mut recorder = Recorder::default();
    let (manager, id, root_id) = load_one(root, &mut recorder);
    let child_id = manager.window(root_id).expect("root").children()[0];

    assert_eq!(
        manager.window(child_id).expect("child").parent(),
        Some(root_id)
    );
    assert_eq!(manager.window(child_id).expect("child").layout(), id);
    assert_eq!(manager.find_window("root:child"), Some(child_id));
    assert_eq!(
        recorder.events,
        vec![
            Event::System(root_id, WindowSystemMessage::Created),
            Event::System(child_id, WindowSystemMessage::Created),
            Event::Layout(id, LayoutCallbackPhase::Initialize),
        ]
    );
}

#[test]
fn bounds_accumulate_parent_relative_coordinates() {
    let child = definition("Child", (10, 20, 30, 40), enabled(), vec![]);
    let root = definition("Root", (100, 50, 200, 120), enabled(), vec![child]);
    let mut recorder = Recorder::default();
    let (manager, _, root_id) = load_one(root, &mut recorder);
    let child_id = manager.window(root_id).expect("root").children()[0];

    assert_eq!(
        manager.bounds(child_id),
        Some(WindowBounds {
            x: 110,
            y: 70,
            width: 30,
            height: 40
        })
    );
    assert!(!manager.is_hidden(root_id));
    assert!(manager.is_enabled(child_id));
}

#[test]
fn hit_testing_prefers_frontmost_child_and_respects_ancestor_state() {
    let first = definition("First", (0, 0, 100, 100), enabled(), vec![]);
    let second = definition("Second", (0, 0, 100, 100), enabled(), vec![]);
    let root = definition("Root", (10, 10, 150, 150), enabled(), vec![first, second]);
    let mut recorder = Recorder::default();
    let (mut manager, _, root_id) = load_one(root, &mut recorder);
    let children = manager.window(root_id).expect("root").children();
    let topmost = children[0];

    assert_eq!(
        manager.hit_test(
            WindowPoint::new(20, 20),
            WindowStatus::empty(),
            WindowStatus::empty()
        ),
        Some(topmost)
    );
    manager.set_hidden(root_id, true).expect("hide root");
    assert_eq!(
        manager.hit_test(
            WindowPoint::new(20, 20),
            WindowStatus::empty(),
            WindowStatus::empty()
        ),
        None
    );
    manager.set_hidden(root_id, false).expect("show root");
    manager.set_enabled(root_id, false).expect("disable root");
    assert_eq!(
        manager.hit_test(
            WindowPoint::new(20, 20),
            WindowStatus::empty(),
            WindowStatus::empty()
        ),
        None
    );
}

#[test]
fn draw_order_groups_roots_and_reverses_siblings() {
    let first_child = with_callbacks(
        definition("FirstChild", (0, 0, 5, 5), enabled(), vec![]),
        "",
        "",
        "draw",
    );
    let second_child = with_callbacks(
        definition("SecondChild", (5, 0, 5, 5), enabled(), vec![]),
        "",
        "",
        "draw",
    );
    let below = with_callbacks(
        definition(
            "Below",
            (0, 0, 20, 20),
            enabled() | WindowStatus::BELOW,
            vec![],
        ),
        "",
        "",
        "draw",
    );
    let middle = with_callbacks(
        definition(
            "Middle",
            (0, 0, 20, 20),
            enabled() | WindowStatus::SEE_THRU,
            vec![first_child, second_child],
        ),
        "",
        "",
        "draw",
    );
    let above = with_callbacks(
        definition(
            "Above",
            (0, 0, 20, 20),
            enabled() | WindowStatus::ABOVE,
            vec![],
        ),
        "",
        "",
        "draw",
    );
    let mut recorder = Recorder::default();
    let mut manager = WindowManager::default();
    manager.load_layout(&layout(vec![below, middle, above]), &mut recorder);
    let order = manager.draw_order();

    assert_eq!(order.len(), 4);
    assert_eq!(
        manager.window(order[0]).expect("below").definition().name,
        "Below"
    );
    assert_eq!(
        manager
            .window(order[1])
            .expect("first child")
            .definition()
            .name,
        "FirstChild"
    );
    assert_eq!(
        manager
            .window(order[2])
            .expect("second child")
            .definition()
            .name,
        "SecondChild"
    );
    assert_eq!(
        manager.window(order[3]).expect("above").definition().name,
        "Above"
    );
    recorder.events.clear();
    manager.draw(&mut recorder);
    assert_eq!(
        recorder
            .events
            .iter()
            .filter(|event| matches!(event, Event::Draw(_)))
            .count(),
        4
    );
}

#[test]
fn destroy_is_deferred_and_callbacks_run_from_children_to_parent() {
    let child = with_callbacks(
        definition("Child", (0, 0, 20, 20), enabled(), vec![]),
        "child_system",
        "",
        "",
    );
    let root = with_callbacks(
        definition("Root", (0, 0, 100, 100), enabled(), vec![child]),
        "root_system",
        "",
        "",
    );
    let mut recorder = Recorder::default();
    let (mut manager, _, root_id) = load_one(root, &mut recorder);
    let child_id = manager.window(root_id).expect("root").children()[0];
    recorder.events.clear();

    manager.destroy_window(root_id).expect("queue destruction");
    assert!(manager.window(root_id).is_some());
    assert_eq!(manager.roots().len(), 0);
    assert!(manager.is_hidden(root_id));
    manager.update(&mut recorder);

    assert!(manager.window(root_id).is_none());
    assert!(manager.window(child_id).is_none());
    let destroyed: Vec<_> = recorder
        .events
        .iter()
        .filter_map(|event| match event {
            Event::System(id, WindowSystemMessage::Destroying) => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(destroyed, vec![child_id, root_id]);
}

#[test]
fn hiding_parent_releases_descendant_capture_and_enable_propagates() {
    let child = definition("Child", (0, 0, 20, 20), enabled(), vec![]);
    let root = definition("Root", (0, 0, 100, 100), enabled(), vec![child]);
    let mut recorder = Recorder::default();
    let (mut manager, _, root_id) = load_one(root, &mut recorder);
    let child_id = manager.window(root_id).expect("root").children()[0];
    manager.capture_mouse(child_id).expect("capture child");

    manager.set_hidden(root_id, true).expect("hide parent");
    assert_eq!(manager.mouse_capture(), None);
    assert!(manager.is_hidden(child_id));
    manager.set_hidden(root_id, false).expect("show parent");
    manager.set_enabled(root_id, false).expect("disable tree");
    assert!(!manager.is_enabled(child_id));
    manager.set_enabled(root_id, true).expect("enable tree");
    assert!(manager.is_enabled(child_id));
}

#[test]
fn destroying_a_root_removes_it_from_layout_ownership() {
    let first = definition("First", (0, 0, 20, 20), enabled(), vec![]);
    let second = definition("Second", (20, 0, 20, 20), enabled(), vec![]);
    let mut recorder = Recorder::default();
    let mut manager = WindowManager::default();
    let layout_id = manager.load_layout(&layout(vec![first, second]), &mut recorder);
    let roots = manager.layout_roots(layout_id).expect("roots").to_vec();
    let destroyed = roots[0];

    manager.destroy_window(destroyed).expect("destroy root");
    assert_eq!(manager.layout_roots(layout_id), Some(&roots[1..]));
    manager.update(&mut recorder);
    assert_eq!(manager.layout_roots(layout_id), Some(&roots[1..]));
}

#[test]
fn unloading_layout_runs_shutdown_then_releases_all_windows() {
    let root = with_callbacks(
        definition("Root", (0, 0, 100, 100), enabled(), vec![]),
        "root_system",
        "",
        "",
    );
    let mut recorder = Recorder::default();
    let (mut manager, layout_id, root_id) = load_one(root, &mut recorder);
    recorder.events.clear();

    manager
        .destroy_layout(layout_id, &mut recorder)
        .expect("unload layout");
    assert!(manager.window(root_id).is_some());
    manager.update(&mut recorder);
    assert!(manager.window(root_id).is_none());
    assert_eq!(
        recorder.events,
        vec![
            Event::Layout(layout_id, LayoutCallbackPhase::Shutdown),
            Event::System(root_id, WindowSystemMessage::Destroying),
        ]
    );
    assert_eq!(
        manager.destroy_layout(layout_id, &mut recorder),
        Err(WindowManagerError::UnknownLayout(layout_id))
    );
}

mod input_tests;
mod message_tests;
