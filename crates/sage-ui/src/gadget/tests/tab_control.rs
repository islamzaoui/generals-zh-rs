use super::super::*;
use crate::{
    window_manager::{WindowBounds, WindowManager, WindowPoint},
    window_style::{WindowCallbacks, WindowStatus, WindowStyle, WindowType},
    wnd::{LayoutScript, ScreenRect, WindowDefinition},
};

fn child(name: &str) -> WindowDefinition {
    WindowDefinition {
        type_name: "STATIC_TEXT".to_owned(),
        window_type: Some(WindowType::StaticText),
        name: name.to_owned(),
        status: WindowStatus::ACTIVE | WindowStatus::ENABLED,
        style: WindowStyle::STATIC_TEXT,
        rect: ScreenRect {
            x: 0,
            y: 24,
            width: 160,
            height: 76,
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
        children: Vec::new(),
    }
}

fn tab_control() -> Gadget {
    let definition = WindowDefinition {
        type_name: "TABCONTROL".to_owned(),
        window_type: Some(WindowType::TabControl),
        name: "Tabs".to_owned(),
        status: WindowStatus::ACTIVE | WindowStatus::ENABLED,
        style: WindowStyle::TAB_CONTROL,
        rect: ScreenRect {
            x: 10,
            y: 10,
            width: 200,
            height: 120,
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
        children: vec![child("Pane0"), child("Pane1"), child("Pane2")],
    };
    Gadget::from_definition(&definition)
}

fn layout(windows: Vec<WindowDefinition>) -> LayoutScript {
    LayoutScript {
        version: 1,
        windows,
        ..LayoutScript::default()
    }
}

#[test]
fn tab_control_defaults_to_child_pane_count_and_selects_top_tabs() {
    let mut gadget = tab_control();
    assert_eq!(gadget.tab_control_config().unwrap().tab_count, 3);
    assert_eq!(gadget.active_tab(), Some(0));
    let bounds = WindowBounds {
        x: 10,
        y: 10,
        width: 200,
        height: 120,
    };
    assert_eq!(
        gadget.handle_input(
            GadgetInput::LeftButtonDown {
                position: WindowPoint::new(145, 20)
            },
            bounds,
        ),
        vec![GadgetMessage::TabChanged { index: 2 }]
    );
    assert_eq!(gadget.active_tab(), Some(2));
}

#[test]
fn tab_control_maps_all_four_edges_and_alignment_modes() {
    let bounds = WindowBounds {
        x: 10,
        y: 10,
        width: 200,
        height: 120,
    };
    let cases = [
        (TabEdge::Top, WindowPoint::new(115, 20)),
        (TabEdge::Bottom, WindowPoint::new(115, 115)),
        (TabEdge::Left, WindowPoint::new(20, 60)),
        (TabEdge::Right, WindowPoint::new(185, 60)),
    ];
    for (edge, point) in cases {
        let mut gadget = tab_control();
        gadget
            .set_tab_control_config(TabControlConfig {
                edge,
                orientation: TabOrientation::Leading,
                tab_width: 40,
                tab_height: 20,
                tab_count: 3,
                pane_border: 0,
            })
            .expect("tab config");
        assert_eq!(
            gadget.handle_input(GadgetInput::LeftButtonDown { position: point }, bounds),
            vec![GadgetMessage::TabChanged { index: 2 }]
        );
    }
}

#[test]
fn tab_control_disables_selection_and_validates_configuration() {
    let mut gadget = tab_control();
    gadget.set_tab_disabled(1, true).expect("disable tab");
    assert_eq!(gadget.select_tab(1), Ok(false));
    assert_eq!(gadget.select_tab(2), Ok(true));
    assert_eq!(gadget.select_tab(9), Err(GadgetError::InvalidTabIndex(9)));
    gadget.set_tab_disabled(0, true).expect("disable first tab");
    gadget.set_tab_disabled(2, true).expect("disable final tab");
    assert_eq!(gadget.active_tab(), None);
    assert_eq!(
        gadget.set_tab_control_config(TabControlConfig {
            tab_count: MAX_TAB_PANES + 1,
            ..TabControlConfig::default()
        }),
        Err(GadgetError::InvalidTabControlConfig)
    );
}

#[test]
fn manager_updates_visibility_of_child_panes_on_programmatic_and_pointer_selection() {
    let mut definition = WindowDefinition {
        type_name: "TABCONTROL".to_owned(),
        window_type: Some(WindowType::TabControl),
        name: "Tabs".to_owned(),
        status: WindowStatus::ACTIVE | WindowStatus::ENABLED,
        style: WindowStyle::TAB_CONTROL,
        rect: ScreenRect {
            x: 10,
            y: 10,
            width: 200,
            height: 120,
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
        children: vec![child("Pane0"), child("Pane1")],
    };
    definition.rect.width = 200;
    let mut manager = WindowManager::default();
    let layout_id = manager.load_layout(&layout(vec![definition]), &mut NoopDispatcher);
    let root = manager.layout_roots(layout_id).unwrap()[0];
    let panes = manager
        .window(root)
        .unwrap()
        .children()
        .iter()
        .rev()
        .copied()
        .collect::<Vec<_>>();
    manager
        .set_tab_control_config(
            root,
            TabControlConfig {
                tab_count: 2,
                ..TabControlConfig::default()
            },
        )
        .expect("tab setup");
    assert!(!manager.is_hidden(panes[0]));
    assert!(manager.is_hidden(panes[1]));

    assert!(manager.select_tab(root, 1).expect("programmatic select"));
    assert!(manager.is_hidden(panes[0]));
    assert!(!manager.is_hidden(panes[1]));

    let messages = manager
        .process_gadget_input(
            root,
            GadgetInput::LeftButtonDown {
                position: WindowPoint::new(50, 20),
            },
        )
        .expect("pointer select");
    assert_eq!(messages, vec![GadgetMessage::TabChanged { index: 0 }]);
    assert!(!manager.is_hidden(panes[0]));
    assert!(manager.is_hidden(panes[1]));
}

#[derive(Default)]
struct NoopDispatcher;

impl crate::window_manager::WindowCallbackDispatcher for NoopDispatcher {}
