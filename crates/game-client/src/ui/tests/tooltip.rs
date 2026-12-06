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


#[derive(Default)]
struct DynamicTooltipDispatcher {
    calls: usize,
}

impl WindowCallbackDispatcher for DynamicTooltipDispatcher {
    fn tooltip(
        &mut self,
        _window: WindowId,
        callback: &str,
        label: &str,
    ) -> Option<String> {
        self.calls += 1;
        Some(format!("{callback}:{label}"))
    }
}

#[test]
fn dynamic_tooltip_callback_is_cached_until_pointer_leaves() {
    let mut panel = window("Panel", WindowType::PushButton, "", "", "");
    panel.tooltip_label = "TooltipContext".to_owned();
    panel.tooltip_delay = 1;
    panel.callbacks.tooltip = "BuildTooltip".to_owned();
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
    let mut dispatcher = DynamicTooltipDispatcher::default();
    ui.update(&mut dispatcher);
    assert_eq!(dispatcher.calls, 1);
    assert_eq!(
        ui.tooltip_text(panel_id),
        Some("BuildTooltip:TooltipContext")
    );
    ui.update(&mut dispatcher);
    assert_eq!(dispatcher.calls, 1);

    ui.process_mouse(
        MouseEvent::Moved {
            position: WindowPoint::new(-20, -20),
        },
        &mut recorder,
    )
    .expect("move outside panel");
    ui.update(&mut dispatcher);
    assert_eq!(ui.tooltip_text(panel_id), None);

    ui.process_mouse(
        MouseEvent::Moved {
            position: WindowPoint::new(20, 20),
        },
        &mut recorder,
    )
    .expect("re-enter panel");
    ui.update(&mut dispatcher);
    assert_eq!(dispatcher.calls, 2);
}
