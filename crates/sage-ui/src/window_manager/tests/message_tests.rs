//! GWM numeric-id, dispatch, bubbling, focus, lifecycle, and hover tests.

use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
enum GwmEvent {
    System(WindowId, GwmMessage, WindowMsgData),
    Input(WindowId, GwmMessage, WindowMsgData),
    TypedInput(WindowId, WindowInputEvent),
    TypedSystem(WindowId, WindowSystemMessage),
}

#[derive(Default)]
struct MessageRecorder {
    events: Vec<GwmEvent>,
    input_handled: Option<WindowId>,
    system_handled: Option<WindowId>,
    focus_accept: Option<WindowId>,
}

impl WindowCallbackDispatcher for MessageRecorder {
    fn system(
        &mut self,
        window: WindowId,
        callback: &str,
        message: WindowSystemMessage,
    ) -> WindowCallbackResult {
        if callback.is_empty() {
            return WindowCallbackResult::Ignored;
        }
        self.events.push(GwmEvent::TypedSystem(window, message));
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
        self.events.push(GwmEvent::TypedInput(window, event));
        WindowCallbackResult::Ignored
    }

    fn system_message(
        &mut self,
        window: WindowId,
        callback: &str,
        message: GwmMessage,
        data1: WindowMsgData,
        _data2: WindowMsgData,
    ) -> WindowMsgHandledType {
        if callback.is_empty() {
            return WindowMsgHandledType::Ignored;
        }
        self.events.push(GwmEvent::System(window, message, data1));
        let accepts =
            message == GwmMessage::InputFocus && data1 == 1 && self.focus_accept == Some(window);
        if self.system_handled == Some(window) || accepts {
            WindowMsgHandledType::Handled
        } else {
            WindowMsgHandledType::Ignored
        }
    }

    fn input_message(
        &mut self,
        window: WindowId,
        callback: &str,
        message: GwmMessage,
        data1: WindowMsgData,
        _data2: WindowMsgData,
    ) -> WindowMsgHandledType {
        if callback.is_empty() {
            return WindowMsgHandledType::Ignored;
        }
        self.events.push(GwmEvent::Input(window, message, data1));
        if self.input_handled == Some(window) {
            WindowMsgHandledType::Handled
        } else {
            WindowMsgHandledType::Ignored
        }
    }
}

fn gwm_events(events: &[GwmEvent]) -> Vec<(WindowId, GwmMessage, WindowMsgData)> {
    events
        .iter()
        .filter_map(|event| match event {
            GwmEvent::System(id, message, data) | GwmEvent::Input(id, message, data) => {
                Some((*id, *message, *data))
            }
            _ => None,
        })
        .collect()
}

fn build(
    root: WindowDefinition,
    recorder: &mut MessageRecorder,
) -> (WindowManager, WindowId, WindowId) {
    let mut manager = WindowManager::default();
    let layout_id = manager.load_layout(&layout(vec![root]), recorder);
    let root_id = manager
        .layout_roots(layout_id)
        .and_then(|roots| roots.first().copied())
        .expect("single root");
    let child_id = manager.window(root_id).expect("root").children()[0];
    (manager, root_id, child_id)
}

#[test]
fn numeric_message_ids_match_the_upstream_declaration_order() {
    let expected = [
        "NONE",
        "CREATE",
        "DESTROY",
        "ACTIVATE",
        "ENABLE",
        "LEFT_DOWN",
        "LEFT_UP",
        "LEFT_DOUBLE_CLICK",
        "LEFT_DRAG",
        "MIDDLE_DOWN",
        "MIDDLE_UP",
        "MIDDLE_DOUBLE_CLICK",
        "MIDDLE_DRAG",
        "RIGHT_DOWN",
        "RIGHT_UP",
        "RIGHT_DOUBLE_CLICK",
        "RIGHT_DRAG",
        "MOUSE_ENTERING",
        "MOUSE_LEAVING",
        "WHEEL_UP",
        "WHEEL_DOWN",
        "CHAR",
        "SCRIPT_CREATE",
        "INPUT_FOCUS",
        "MOUSE_POS",
        "IME_CHAR",
        "IME_STRING",
    ];
    assert_eq!(GwmMessage::ALL.len(), expected.len());
    for (index, message) in GwmMessage::ALL.iter().enumerate() {
        let id = u32::try_from(index).expect("message id fits in u32");
        assert_eq!(message.as_u32(), id);
        assert_eq!(GwmMessage::from_u32(id), Some(*message));
        assert_eq!(GwmMessage::try_from(id), Ok(*message));
    }
    assert_eq!(GwmMessage::ImeString.as_u32(), 26);
    assert_eq!(GWM_USER, 32_768);
    assert!(GwmMessage::is_user_message(GWM_USER));
    assert!(!GwmMessage::is_user_message(26));
    assert_eq!(GwmMessage::try_from(27), Err(UnknownGwmMessage(27)));
    assert_eq!(
        GwmMessage::try_from(GWM_USER),
        Err(UnknownGwmMessage(GWM_USER))
    );
    assert_eq!(
        GwmMessage::default_system(WindowId(1), GwmMessage::Create, 0, 0),
        WindowMsgHandledType::Ignored
    );
    assert_eq!(
        GwmMessage::default_input(WindowId(1), GwmMessage::Char, 0, 0),
        WindowMsgHandledType::Ignored
    );
}

#[test]
fn input_bubbling_stops_at_handled_and_reaches_parent_otherwise() {
    let child = with_callbacks(
        definition("Child", (0, 0, 40, 40), enabled(), vec![]),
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
    let mut recorder = MessageRecorder::default();
    let (manager, root_id, child_id) = build(root, &mut recorder);
    recorder.events.clear();

    assert_eq!(
        manager.bubble_input_message(child_id, GwmMessage::Char, 65, 1, &mut recorder),
        WindowMsgHandledType::Ignored
    );
    assert_eq!(
        gwm_events(&recorder.events),
        vec![
            (child_id, GwmMessage::Char, 65),
            (root_id, GwmMessage::Char, 65),
        ]
    );

    recorder.events.clear();
    recorder.input_handled = Some(child_id);
    assert_eq!(
        manager.bubble_input_message(child_id, GwmMessage::Char, 65, 1, &mut recorder),
        WindowMsgHandledType::Handled
    );
    assert_eq!(
        gwm_events(&recorder.events),
        vec![(child_id, GwmMessage::Char, 65)]
    );
}

#[test]
fn system_bubbling_stops_at_handled_and_reaches_parent_otherwise() {
    let child = with_callbacks(
        definition("Child", (0, 0, 40, 40), enabled(), vec![]),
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
    let mut recorder = MessageRecorder::default();
    let (manager, root_id, child_id) = build(root, &mut recorder);
    recorder.events.clear();

    assert_eq!(
        manager.bubble_system_message(child_id, GwmMessage::Activate, 1, 0, &mut recorder),
        WindowMsgHandledType::Ignored
    );
    assert_eq!(
        gwm_events(&recorder.events),
        vec![
            (child_id, GwmMessage::Activate, 1),
            (root_id, GwmMessage::Activate, 1),
        ]
    );

    recorder.events.clear();
    recorder.system_handled = Some(root_id);
    assert_eq!(
        manager.bubble_system_message(child_id, GwmMessage::Activate, 1, 0, &mut recorder),
        WindowMsgHandledType::Handled
    );
}

#[test]
fn focus_sends_false_to_old_then_true_to_new_and_toggles_active() {
    let child = with_callbacks(
        definition("Child", (0, 0, 40, 40), WindowStatus::ENABLED, vec![]),
        "child_system",
        "",
        "",
    );
    let root = with_callbacks(
        definition("Root", (0, 0, 100, 100), WindowStatus::ENABLED, vec![child]),
        "root_system",
        "",
        "",
    );
    let mut recorder = MessageRecorder::default();
    let (mut manager, root_id, child_id) = build(root, &mut recorder);
    recorder.focus_accept = Some(child_id);
    recorder.events.clear();

    assert!(
        manager
            .set_focus(Some(child_id), &mut recorder)
            .expect("focus child")
    );
    assert!(
        manager
            .window(child_id)
            .expect("child")
            .status()
            .contains(WindowStatus::ACTIVE)
    );
    assert_eq!(
        gwm_events(&recorder.events),
        vec![(child_id, GwmMessage::InputFocus, 1)]
    );

    recorder.events.clear();
    recorder.focus_accept = Some(root_id);
    assert!(
        manager
            .set_focus(Some(root_id), &mut recorder)
            .expect("focus root")
    );
    assert!(
        !manager
            .window(child_id)
            .expect("child")
            .status()
            .contains(WindowStatus::ACTIVE)
    );
    assert!(
        manager
            .window(root_id)
            .expect("root")
            .status()
            .contains(WindowStatus::ACTIVE)
    );
    assert_eq!(
        gwm_events(&recorder.events),
        vec![
            (child_id, GwmMessage::InputFocus, 0),
            (root_id, GwmMessage::InputFocus, 1),
        ]
    );
}

#[test]
fn create_and_destroy_messages_are_delivered_by_the_manager() {
    let child = with_callbacks(
        definition("Child", (0, 0, 40, 40), enabled(), vec![]),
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
    let mut recorder = MessageRecorder::default();
    let (mut manager, root_id, child_id) = build(root, &mut recorder);

    assert_eq!(
        gwm_events(&recorder.events),
        vec![
            (root_id, GwmMessage::Create, 0),
            (child_id, GwmMessage::Create, 0),
        ]
    );

    recorder.events.clear();
    manager.destroy_window(root_id).expect("destroy tree");
    manager.update(&mut recorder);
    assert_eq!(
        gwm_events(&recorder.events),
        vec![
            (child_id, GwmMessage::Destroy, 0),
            (root_id, GwmMessage::Destroy, 0),
        ]
    );
}

#[test]
fn hover_transitions_send_leaving_and_entering_input_messages() {
    let child = with_callbacks(
        definition("Child", (0, 0, 50, 50), enabled(), vec![]),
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
    let mut recorder = MessageRecorder::default();
    let (mut manager, root_id, child_id) = build(root, &mut recorder);
    recorder.events.clear();

    manager.process_mouse(
        MouseEvent::Moved {
            position: WindowPoint::new(10, 10),
        },
        &mut recorder,
    );
    assert_eq!(
        gwm_events(&recorder.events),
        vec![(child_id, GwmMessage::MouseEntering, 0)]
    );

    recorder.events.clear();
    manager.process_mouse(
        MouseEvent::Moved {
            position: WindowPoint::new(90, 90),
        },
        &mut recorder,
    );
    assert_eq!(
        gwm_events(&recorder.events),
        vec![
            (child_id, GwmMessage::MouseLeaving, 0),
            (root_id, GwmMessage::MouseEntering, 0),
        ]
    );
}

#[test]
fn wheel_and_key_input_send_upstream_messages_alongside_typed_events() {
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
    let mut recorder = MessageRecorder::default();
    let (mut manager, _root_id, child_id) = build(root, &mut recorder);
    recorder.focus_accept = Some(child_id);
    assert!(
        manager
            .set_focus(Some(child_id), &mut recorder)
            .expect("focus")
    );
    manager.process_mouse(
        MouseEvent::Moved {
            position: WindowPoint::new(10, 10),
        },
        &mut recorder,
    );
    recorder.events.clear();

    manager.process_mouse(
        MouseEvent::Wheel {
            position: WindowPoint::new(10, 10),
            delta: -120,
        },
        &mut recorder,
    );
    let messages = gwm_events(&recorder.events);
    assert!(messages.contains(&(child_id, GwmMessage::WheelDown, 0)));

    recorder.events.clear();
    manager.process_key(65, 1, &mut recorder);
    assert!(messages_contains(
        &recorder.events,
        child_id,
        GwmMessage::Char,
        65
    ));
    assert!(recorder.events.iter().any(|event| matches!(
        event,
        GwmEvent::TypedInput(_, WindowInputEvent::Key { key: 65, .. })
    )));
}

fn messages_contains(
    events: &[GwmEvent],
    window: WindowId,
    message: GwmMessage,
    data: WindowMsgData,
) -> bool {
    gwm_events(events).contains(&(window, message, data))
}
