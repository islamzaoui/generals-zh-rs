use super::*;

#[test]
fn tooltip_visibility_obeys_wnd_delay_and_resets_when_pointer_leaves() {
    let mut panel = window("Panel", WindowType::PushButton, "", "", "");
    panel.tooltip_label = "A helpful tooltip".to_owned();
    panel.tooltip_delay = 2;
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(&layout(vec![panel]), &mut recorder);
    let panel_id = ui.window_manager().layout_roots(layout_id).unwrap()[0];

    ui.process_mouse(
        MouseEvent::Moved {
            position: WindowPoint::new(20, 20),
        },
        &mut recorder,
    )
    .expect("move into panel");
    ui.update(&mut recorder);
    assert!(!ui.tooltip_ready(panel_id, 2));
    ui.update(&mut recorder);
    assert!(ui.tooltip_ready(panel_id, 2));

    ui.process_mouse(
        MouseEvent::Moved {
            position: WindowPoint::new(-20, -20),
        },
        &mut recorder,
    )
    .expect("move outside panel");
    assert!(!ui.tooltip_ready(panel_id, 0));
    ui.update(&mut recorder);
    assert!(!ui.tooltip_ready(panel_id, 1));
}
