use super::*;

fn transition(name: &str, style: UiTransitionStyle, delay: u32) -> UiTransitionWindowDefinition {
    UiTransitionWindowDefinition {
        window_name: name.to_owned(),
        style,
        frame_delay: delay,
    }
}

#[test]
fn named_transition_groups_apply_fade_and_scale_on_the_frame_clock() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(
        &layout(vec![window("Panel", WindowType::User, "", "", "")]),
        &mut recorder,
    );
    let panel = ui.window_manager().layout_roots(layout_id).unwrap()[0];

    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "PanelFade".to_owned(),
        fire_once: true,
        windows: vec![transition("Panel", UiTransitionStyle::WindowFade, 2)],
    });
    assert!(ui.has_transition_group("panelfade"));
    ui.set_transition_group("PanelFade", true);
    assert!(ui.transition_visual(panel).unwrap().opacity.abs() < 0.001);

    ui.advance_transitions(2.0);
    assert_eq!(ui.transition_visual(panel).unwrap().opacity, 0.0);
    ui.advance_transitions(5.0);
    let faded = ui.transition_visual(panel).expect("active fade");
    assert!((faded.opacity - 0.5).abs() < 0.001);
    ui.advance_transitions(5.0);
    assert!(ui.transition_visual(panel).is_none());

    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "PanelScale".to_owned(),
        fire_once: false,
        windows: vec![transition("Panel", UiTransitionStyle::WindowScaleUp, 0)],
    });
    ui.set_transition_group("PanelScale", true);
    ui.advance_transitions(3.0);
    let scaled = ui.transition_visual(panel).expect("active scale");
    assert!((scaled.scale - 0.6).abs() < 0.001);
    ui.advance_transitions(3.0);
    assert!((ui.transition_visual(panel).unwrap().scale - 1.0).abs() < 0.001);
}

#[test]
fn transition_groups_can_reverse_and_remove_pending_work() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(
        &layout(vec![window("Panel", WindowType::User, "", "", "")]),
        &mut recorder,
    );
    let panel = ui.window_manager().layout_roots(layout_id).unwrap()[0];
    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "Forward".to_owned(),
        fire_once: false,
        windows: vec![transition("Panel", UiTransitionStyle::WindowScaleUp, 0)],
    });
    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "Back".to_owned(),
        fire_once: false,
        windows: vec![transition("Panel", UiTransitionStyle::WindowScaleUp, 0)],
    });

    ui.set_transition_group("Forward", true);
    ui.advance_transitions(4.0);
    assert!((ui.transition_visual(panel).unwrap().scale - (0.2 + 0.8 * 4.0 / 6.0)).abs() < 0.001);
    ui.reverse_transition_group("Forward");
    ui.advance_transitions(3.0);
    assert!((ui.transition_visual(panel).unwrap().scale - 0.6).abs() < 0.001);

    ui.set_transition_group("Back", false);
    ui.remove_transition_group("Back", false);
    assert!(ui.transition_visual(panel).is_some());
    ui.remove_transition_group("Forward", false);
    assert!(ui.transition_visual(panel).is_none());
}

#[test]
fn transition_bounds_scale_around_the_original_window_center() {
    let bounds = WindowBounds {
        x: 10,
        y: 20,
        width: 100,
        height: 40,
    };
    let transformed = UiTransitionVisual {
        opacity: 0.5,
        scale: 0.5,
    }
    .transform_bounds(bounds);
    assert_eq!(
        transformed,
        WindowBounds {
            x: 35,
            y: 30,
            width: 50,
            height: 20,
        }
    );
}
