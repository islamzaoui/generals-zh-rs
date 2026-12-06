use super::super::*;
use crate::{
    window_manager::{WindowBounds, WindowManager, WindowPoint},
    window_style::{WindowCallbacks, WindowStatus, WindowStyle, WindowType},
    wnd::{LayoutScript, ScreenRect, WindowDefinition},
};

fn definition(kind: WindowType, status: WindowStatus, style: WindowStyle) -> WindowDefinition {
    WindowDefinition {
        type_name: kind.name().to_owned(),
        window_type: Some(kind),
        name: "Control".to_owned(),
        status,
        style: style | kind.base_style(),
        rect: ScreenRect {
            x: 10,
            y: 10,
            width: 120,
            height: 24,
            creation_width: 800,
            creation_height: 600,
        },
        text_label: "GUI:Control".to_owned(),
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

fn enabled() -> WindowStatus {
    WindowStatus::ACTIVE | WindowStatus::ENABLED
}

fn layout(windows: Vec<WindowDefinition>) -> LayoutScript {
    LayoutScript {
        version: 1,
        windows,
        ..LayoutScript::default()
    }
}

#[test]
fn push_button_selects_on_release_by_default_and_on_down_when_configured() {
    let bounds = WindowBounds {
        x: 10,
        y: 10,
        width: 120,
        height: 24,
    };
    let mut button = Gadget::from_definition(&definition(
        WindowType::PushButton,
        enabled(),
        WindowStyle::empty(),
    ));
    assert_eq!(
        button.handle_input(
            GadgetInput::LeftButtonDown {
                position: WindowPoint::new(20, 20),
            },
            bounds,
        ),
        Vec::<GadgetMessage>::new()
    );
    assert_eq!(
        button.handle_input(
            GadgetInput::LeftButtonUp {
                position: WindowPoint::new(20, 20),
            },
            bounds,
        ),
        vec![GadgetMessage::Selected]
    );

    let mut on_down = Gadget::from_definition(&definition(
        WindowType::PushButton,
        enabled() | WindowStatus::ON_MOUSE_DOWN,
        WindowStyle::empty(),
    ));
    assert_eq!(
        on_down.handle_input(
            GadgetInput::LeftButtonDown {
                position: WindowPoint::new(20, 20),
            },
            bounds,
        ),
        vec![GadgetMessage::Selected]
    );
    assert_eq!(
        on_down.handle_input(
            GadgetInput::LeftButtonUp {
                position: WindowPoint::new(20, 20),
            },
            bounds,
        ),
        Vec::<GadgetMessage>::new()
    );
}

#[test]
fn check_like_button_toggles_and_selects_on_mouse_down() {
    let mut gadget = Gadget::from_definition(&definition(
        WindowType::PushButton,
        enabled() | WindowStatus::CHECK_LIKE,
        WindowStyle::empty(),
    ));
    let bounds = WindowBounds {
        x: 10,
        y: 10,
        width: 120,
        height: 24,
    };

    assert_eq!(
        gadget.handle_input(
            GadgetInput::LeftButtonDown {
                position: WindowPoint::new(20, 20),
            },
            bounds,
        ),
        vec![GadgetMessage::Selected]
    );
    assert_eq!(gadget.is_checked(), Some(true));
}

#[test]
fn checkbox_toggles_on_inside_release_and_keyboard_activation() {
    let mut gadget = Gadget::from_definition(&definition(
        WindowType::CheckBox,
        enabled(),
        WindowStyle::MOUSE_TRACK,
    ));
    let bounds = WindowBounds {
        x: 10,
        y: 10,
        width: 120,
        height: 24,
    };

    gadget.handle_input(GadgetInput::PointerEnter, bounds);
    assert_eq!(
        gadget.handle_input(
            GadgetInput::LeftButtonUp {
                position: WindowPoint::new(20, 20),
            },
            bounds,
        ),
        vec![GadgetMessage::Selected]
    );
    assert_eq!(gadget.is_checked(), Some(true));
    assert_eq!(
        gadget.handle_input(
            GadgetInput::Key {
                key: GadgetKey::Activate,
                state: GadgetKeyState::Down,
            },
            bounds,
        ),
        vec![GadgetMessage::Selected]
    );
    assert_eq!(gadget.is_checked(), Some(false));
    assert_eq!(
        gadget.handle_input(GadgetInput::PointerLeave, bounds),
        vec![GadgetMessage::MouseLeaving]
    );
}

#[test]
fn radio_button_selects_once_and_requires_explicit_group_for_exclusivity() {
    let mut gadget = Gadget::from_definition(&definition(
        WindowType::RadioButton,
        enabled(),
        WindowStyle::empty(),
    ));
    gadget.set_radio_group(7, 2).expect("radio group");
    let bounds = WindowBounds {
        x: 10,
        y: 10,
        width: 120,
        height: 24,
    };

    assert_eq!(
        gadget.handle_input(
            GadgetInput::LeftButtonUp {
                position: WindowPoint::new(20, 20),
            },
            bounds,
        ),
        vec![GadgetMessage::Selected]
    );
    assert_eq!(gadget.is_radio_selected(), Some(true));
    assert_eq!(
        gadget.handle_input(
            GadgetInput::LeftButtonUp {
                position: WindowPoint::new(20, 20),
            },
            bounds,
        ),
        Vec::<GadgetMessage>::new()
    );
}

#[test]
fn sliders_map_both_axes_and_emit_track_and_done_messages() {
    let mut horizontal = Gadget::from_definition(&definition(
        WindowType::HorizontalSlider,
        enabled(),
        WindowStyle::empty(),
    ));
    horizontal
        .set_slider_range(-10, 10)
        .expect("configure horizontal range");
    let bounds = WindowBounds {
        x: 0,
        y: 0,
        width: 113,
        height: 16,
    };
    assert_eq!(
        horizontal.handle_input(
            GadgetInput::LeftButtonDown {
                position: WindowPoint::new(31, 8),
            },
            bounds,
        ),
        vec![GadgetMessage::SliderTrack {
            min: -10,
            max: 10,
            position: -5,
        }]
    );
    assert_eq!(
        horizontal.handle_input(
            GadgetInput::LeftButtonUp {
                position: WindowPoint::new(112, 8),
            },
            bounds,
        ),
        vec![GadgetMessage::SliderDone {
            min: -10,
            max: 10,
            position: 10,
        }]
    );

    let mut vertical = Gadget::from_definition(&definition(
        WindowType::VerticalSlider,
        enabled(),
        WindowStyle::empty(),
    ));
    let vertical_bounds = WindowBounds {
        x: 0,
        y: 0,
        width: 16,
        height: 113,
    };
    vertical.handle_input(
        GadgetInput::LeftButtonDown {
            position: WindowPoint::new(8, 0),
        },
        vertical_bounds,
    );
    assert_eq!(vertical.slider_values(), Some((0, 100, 100)));
}

#[test]
fn slider_setters_validate_ranges_and_clamp_positions() {
    let mut gadget = Gadget::from_definition(&definition(
        WindowType::HorizontalSlider,
        enabled(),
        WindowStyle::empty(),
    ));
    assert_eq!(
        gadget.set_slider_range(8, 2),
        Err(GadgetError::InvalidSliderRange { min: 8, max: 2 })
    );
    gadget.set_slider_range(20, 30).expect("valid slider range");
    assert_eq!(gadget.slider_values(), Some((20, 30, 20)));
    gadget.set_slider_position(99).expect("set slider position");
    assert_eq!(gadget.slider_values(), Some((20, 30, 30)));
}

#[test]
fn progress_bar_accepts_only_upstream_percentage_range() {
    let mut gadget = Gadget::from_definition(&definition(
        WindowType::ProgressBar,
        enabled(),
        WindowStyle::empty(),
    ));
    gadget.set_progress(75).expect("set progress");
    assert_eq!(gadget.progress(), Some(75));
    assert_eq!(
        gadget.set_progress(101),
        Err(GadgetError::InvalidProgress(101))
    );
    assert_eq!(
        gadget.set_progress(-1),
        Err(GadgetError::InvalidProgress(-1))
    );
    assert_eq!(gadget.progress(), Some(75));
}

#[test]
fn static_text_owns_a_mutable_label() {
    let mut gadget = Gadget::from_definition(&definition(
        WindowType::StaticText,
        enabled(),
        WindowStyle::empty(),
    ));
    assert_eq!(gadget.label(), "GUI:Control");
    gadget.set_label("Updated text");
    assert_eq!(gadget.label(), "Updated text");
}

#[test]
fn manager_enforces_radio_exclusivity_by_group_and_screen() {
    let first_definition = definition(WindowType::RadioButton, enabled(), WindowStyle::empty());
    let mut second_definition =
        definition(WindowType::RadioButton, enabled(), WindowStyle::empty());
    second_definition.name = "RadioB".to_owned();
    let mut manager = WindowManager::default();
    let layout_id = manager.load_layout(
        &layout(vec![first_definition, second_definition]),
        &mut NoopDispatcher,
    );
    let roots = manager
        .layout_roots(layout_id)
        .expect("layout roots")
        .to_vec();
    let first = roots[0];
    let second = roots[1];
    manager
        .gadget_mut(first)
        .expect("first radio")
        .set_radio_group(3, 1)
        .expect("first group");
    manager
        .gadget_mut(second)
        .expect("second radio")
        .set_radio_group(3, 1)
        .expect("second group");
    manager
        .gadget_mut(first)
        .expect("first radio")
        .set_radio_selected(true)
        .expect("initial selection");

    let messages = manager
        .process_gadget_input(
            second,
            GadgetInput::LeftButtonUp {
                position: WindowPoint::new(20, 20),
            },
        )
        .expect("radio input");
    assert_eq!(messages, vec![GadgetMessage::Selected]);
    assert_eq!(
        manager.gadget(first).unwrap().is_radio_selected(),
        Some(false)
    );
    assert_eq!(
        manager.gadget(second).unwrap().is_radio_selected(),
        Some(true)
    );
}

#[test]
fn disabled_windows_ignore_input_but_allow_programmatic_state_updates() {
    let window = definition(
        WindowType::CheckBox,
        WindowStatus::ACTIVE,
        WindowStyle::empty(),
    );
    let mut manager = WindowManager::default();
    let layout_id = manager.load_layout(&layout(vec![window]), &mut NoopDispatcher);
    let id = manager.layout_roots(layout_id).expect("layout roots")[0];

    assert_eq!(
        manager
            .process_gadget_input(
                id,
                GadgetInput::Key {
                    key: GadgetKey::Activate,
                    state: GadgetKeyState::Down,
                },
            )
            .expect("ignored key"),
        Vec::<GadgetMessage>::new()
    );
    manager
        .gadget_mut(id)
        .expect("checkbox")
        .set_checked(true)
        .expect("programmatic check");
    assert_eq!(manager.gadget(id).unwrap().is_checked(), Some(true));
}

#[derive(Default)]
struct NoopDispatcher;

impl crate::window_manager::WindowCallbackDispatcher for NoopDispatcher {}
