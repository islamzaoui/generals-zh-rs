//! Focus and pointer-input regression tests.

use super::*;

#[test]
fn input_bubbles_from_child_to_parent_until_handled() {
    let child = with_callbacks(
        definition("Child", (0, 0, 80, 80), enabled(), vec![]),
        "",
        "child_input",
        "",
    );
    let root = with_callbacks(
        definition("Root", (0, 0, 100, 100), enabled(), vec![child]),
        "",
        "root_input",
        "",
    );
    let mut recorder = Recorder::default();
    let (mut manager, _, root_id) = load_one(root, &mut recorder);
    let child_id = manager
        .window(root_id)
        .expect("root")
        .children()
        .first()
        .copied()
        .expect("child window");
    recorder.events.clear();
    recorder.input_handled = Some(root_id);

    assert!(manager.process_mouse(
        MouseEvent::Moved {
            position: WindowPoint::new(10, 10)
        },
        &mut recorder
    ));
    let inputs: Vec<_> = recorder
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Input(id, _) => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(inputs, vec![child_id, root_id]);
}

#[test]
fn focus_negotiates_through_parent_and_rejects_nofocus_windows() {
    let no_focus = definition(
        "NoFocus",
        (0, 0, 10, 10),
        enabled() | WindowStatus::NOFOCUS,
        vec![],
    );
    let child = with_callbacks(
        definition("Child", (0, 0, 30, 30), enabled(), vec![no_focus]),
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
    let no_focus_id = manager.window(child_id).expect("child").children()[0];
    recorder.focus_accept = Some(root_id);
    recorder.events.clear();

    assert!(
        manager
            .set_focus(Some(child_id), &mut recorder)
            .expect("focus request")
    );
    assert_eq!(manager.keyboard_focus(), Some(child_id));
    assert_eq!(
        manager.set_focus(Some(no_focus_id), &mut recorder),
        Ok(false)
    );
    let gained: Vec<_> = recorder
        .events
        .iter()
        .filter_map(|event| match event {
            Event::System(id, WindowSystemMessage::FocusChanged(true)) => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(gained, vec![child_id, root_id]);
}

#[test]
fn mouse_capture_routes_outside_bounds_and_rejects_a_second_owner() {
    let first = with_callbacks(
        definition("First", (0, 0, 40, 40), enabled(), vec![]),
        "",
        "input",
        "",
    );
    let second = definition("Second", (100, 100, 40, 40), enabled(), vec![]);
    let mut recorder = Recorder::default();
    let mut manager = WindowManager::default();
    let layout_id = manager.load_layout(&layout(vec![first, second]), &mut recorder);
    let roots = manager.layout_roots(layout_id).expect("roots").to_vec();
    let captured = roots[0];

    assert_eq!(manager.capture_mouse(captured), Ok(()));
    assert_eq!(
        manager.capture_mouse(roots[1]),
        Err(WindowManagerError::MouseAlreadyCaptured(captured))
    );
    recorder.input_handled = Some(captured);
    assert!(manager.process_mouse(
        MouseEvent::Moved {
            position: WindowPoint::new(300, 300)
        },
        &mut recorder
    ));
    assert_eq!(manager.release_mouse(captured), Ok(true));
    assert!(!manager.process_mouse(
        MouseEvent::Moved {
            position: WindowPoint::new(300, 300)
        },
        &mut recorder
    ));
}

#[test]
fn modal_stack_restricts_hit_testing_and_deduplicates_entries() {
    let first = definition("First", (0, 0, 100, 100), enabled(), vec![]);
    let second = definition("Second", (0, 0, 100, 100), enabled(), vec![]);
    let mut recorder = Recorder::default();
    let mut manager = WindowManager::default();
    let id = manager.load_layout(&layout(vec![first, second]), &mut recorder);
    let roots = manager.layout_roots(id).expect("roots");
    let modal = roots[1];

    manager.set_modal(modal).expect("modal root");
    manager.set_modal(modal).expect("re-promote modal root");
    assert_eq!(manager.modal_window(), Some(modal));
    assert_eq!(
        manager.hit_test(
            WindowPoint::new(10, 10),
            WindowStatus::empty(),
            WindowStatus::empty()
        ),
        Some(modal)
    );
    assert_eq!(manager.unset_modal(modal), Ok(true));
    assert_eq!(manager.unset_modal(modal), Ok(false));
}

#[test]
fn tab_navigation_wraps_and_modal_state_suspends_traversal() {
    let tabs = (0..3)
        .map(|index| {
            definition(
                &format!("Tab{index}"),
                (index * 10, 0, 10, 10),
                enabled() | WindowStatus::TABSTOP,
                vec![],
            )
        })
        .collect();
    let root = with_callbacks(
        definition("Root", (0, 0, 100, 30), enabled(), tabs),
        "root_system",
        "",
        "",
    );
    let mut recorder = Recorder::default();
    let (mut manager, _, root_id) = load_one(root, &mut recorder);
    let children = manager.window(root_id).expect("root").children().to_vec();
    manager
        .register_tab_order(&[children[2], children[1], children[0]])
        .expect("tab order");
    recorder.focus_accept = Some(root_id);

    assert!(manager.focus_next(false, &mut recorder).expect("first tab"));
    assert_eq!(manager.keyboard_focus(), Some(children[2]));
    assert!(
        manager
            .focus_next(false, &mut recorder)
            .expect("second tab")
    );
    assert_eq!(manager.keyboard_focus(), Some(children[1]));
    assert!(
        manager
            .focus_next(true, &mut recorder)
            .expect("previous tab")
    );
    assert_eq!(manager.keyboard_focus(), Some(children[2]));
    manager.set_modal(root_id).expect("modal root");
    assert!(
        !manager
            .focus_next(false, &mut recorder)
            .expect("modal tab suppression")
    );
}

#[test]
fn modal_window_must_be_a_root_and_focus_keys_bubble() {
    let child = with_callbacks(
        definition("Child", (0, 0, 50, 50), enabled(), vec![]),
        "child_system",
        "child_input",
        "",
    );
    let root = with_callbacks(
        definition("Root", (0, 0, 100, 100), enabled(), vec![child]),
        "root_system",
        "root_input",
        "",
    );
    let mut recorder = Recorder::default();
    let (mut manager, _, root_id) = load_one(root, &mut recorder);
    let child_id = manager.window(root_id).expect("root").children()[0];

    assert_eq!(
        manager.set_modal(child_id),
        Err(WindowManagerError::ModalWindowMustBeRoot(child_id))
    );
    recorder.focus_accept = Some(root_id);
    assert!(
        manager
            .set_focus(Some(child_id), &mut recorder)
            .expect("focus")
    );
    recorder.input_handled = Some(root_id);
    recorder.events.clear();
    assert!(manager.process_key(65, 1, &mut recorder));
    assert!(!manager.process_key(0, 1, &mut recorder));
    let input_ids: Vec<_> = recorder
        .events
        .iter()
        .filter_map(|event| match event {
            Event::Input(id, _) => Some(*id),
            _ => None,
        })
        .collect();
    assert_eq!(input_ids, vec![child_id, root_id]);
}
