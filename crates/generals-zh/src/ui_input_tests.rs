use super::*;
use game_client::{UiTransitionGroupDefinition, UiTransitionStyle, UiTransitionWindowDefinition};
use sage_ui::{
    GameText, LayoutDefaults, LayoutScript, ScreenRect, WindowCallbacks, WindowDefinition,
    WindowStatus, WindowType,
};
use sage_vfs::VirtualFileSystem;
use winit::dpi::PhysicalSize;

fn definition(name: &str, kind: WindowType) -> WindowDefinition {
    WindowDefinition {
        type_name: kind.name().to_owned(),
        window_type: Some(kind),
        name: name.to_owned(),
        status: WindowStatus::ACTIVE | WindowStatus::ENABLED,
        style: kind.base_style(),
        rect: ScreenRect {
            x: 0,
            y: 0,
            width: 160,
            height: 32,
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

fn menu_ui() -> (GameClientUi, UiShellCallbacks) {
    let definitions = [
        definition("MainMenu.wnd:MapBorder", WindowType::User),
        definition("MainMenu.wnd:MapBorder1", WindowType::User),
        definition("MainMenu.wnd:MapBorder2", WindowType::User),
        definition("MainMenu.wnd:MapBorder3", WindowType::User),
        definition("MainMenu.wnd:MapBorder4", WindowType::User),
        definition("MainMenu.wnd:ButtonMultiplayer", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonOnline", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonNetwork", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonMultiBack", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonSkirmish", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonChallenge", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonUSA", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonGLA", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonChina", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonReplay", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonLoadGame", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonCredits", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonOptions", WindowType::PushButton),
        definition("MainMenu.wnd:ButtonExit", WindowType::PushButton),
    ];
    let script = LayoutScript {
        version: 1,
        init: String::new(),
        update: String::new(),
        shutdown: String::new(),
        defaults: LayoutDefaults::default(),
        windows: definitions.into(),
    };
    let mut ui = GameClientUi::new();
    let mut callbacks = UiShellCallbacks::default();
    ui.load_layout(&script, &mut callbacks);
    for id in ui.window_manager().draw_order() {
        if let Some(window) = ui.window_manager().window(id) {
            callbacks.bind_window(id, window.definition().name.clone());
        }
    }
    (ui, callbacks)
}

#[test]
fn multiplayer_and_back_buttons_toggle_separate_dropdowns() {
    let (mut ui, mut callbacks) = menu_ui();
    let multiplayer = ui
        .window_manager()
        .find_window("MainMenu.wnd:ButtonMultiplayer")
        .unwrap();
    callbacks.enqueue_for_window(multiplayer, GadgetMessage::Selected);
    let vfs = VirtualFileSystem::default();
    let game_text = GameText::new();
    let size = PhysicalSize::new(800, 600);
    apply_main_menu_commands(&mut ui, &mut callbacks, &vfs, size, &game_text);

    assert!(
        ui.window_manager().is_hidden(
            ui.window_manager()
                .find_window("MainMenu.wnd:MapBorder2")
                .unwrap()
        )
    );
    assert!(
        !ui.window_manager().is_hidden(
            ui.window_manager()
                .find_window("MainMenu.wnd:MapBorder1")
                .unwrap()
        )
    );

    let back = ui
        .window_manager()
        .find_window("MainMenu.wnd:ButtonMultiBack")
        .unwrap();
    callbacks.enqueue_for_window(back, GadgetMessage::Selected);
    apply_main_menu_commands(&mut ui, &mut callbacks, &vfs, size, &game_text);

    assert!(
        !ui.window_manager().is_hidden(
            ui.window_manager()
                .find_window("MainMenu.wnd:MapBorder2")
                .unwrap()
        )
    );
    assert!(
        ui.window_manager().is_hidden(
            ui.window_manager()
                .find_window("MainMenu.wnd:MapBorder1")
                .unwrap()
        )
    );
}

#[test]
fn selecting_exit_sets_the_application_quit_flag() {
    let (_ui, mut callbacks) = menu_ui();
    let exit = callbacks
        .window_names
        .iter()
        .find_map(|(id, name)| name.ends_with(":ButtonExit").then_some(*id))
        .unwrap();
    callbacks.enqueue_for_window(exit, GadgetMessage::Selected);
    apply_main_menu_commands(
        &mut GameClientUi::new(),
        &mut callbacks,
        &VirtualFileSystem::default(),
        PhysicalSize::new(800, 600),
        &GameText::new(),
    );
    assert!(callbacks.quit_requested());
}

#[test]
fn native_mouse_buttons_and_keyboard_shortcuts_map_to_gadgets() {
    assert_eq!(
        translate_mouse_button(WinitMouseButton::Left),
        Some(MouseButton::Left)
    );
    assert_eq!(translate_mouse_button(WinitMouseButton::Other(4)), None);
    assert_eq!(
        translate_key(PhysicalKey::Code(KeyCode::Tab), false),
        Some(GadgetKey::FocusNext)
    );
    assert_eq!(
        translate_key(PhysicalKey::Code(KeyCode::Tab), true),
        Some(GadgetKey::FocusPrevious)
    );
    assert_eq!(
        translate_key(PhysicalKey::Code(KeyCode::ArrowDown), false),
        Some(GadgetKey::MoveDown)
    );
    assert_eq!(
        translate_key(PhysicalKey::Code(KeyCode::Backspace), false),
        Some(GadgetKey::Backspace)
    );
}

#[test]
fn wheel_accumulator_preserves_fractional_pixel_motion_and_sign() {
    let mut wheel = WheelAccumulator::default();
    assert_eq!(wheel.push_pixels(15.0), 0);
    assert_eq!(wheel.push_pixels(15.0), 0);
    assert_eq!(wheel.push_pixels(15.0), 1);
    assert_eq!(wheel.push_lines(-2.0), -1);
    assert_eq!(wheel.push_lines(f64::NAN), 0);
}

#[test]
fn physical_pointer_coordinates_are_finite_rounded_and_saturated() {
    assert_eq!(physical_coordinate(12.6), 13);
    assert_eq!(physical_coordinate(-2.4), -2);
    assert_eq!(physical_coordinate(f64::NAN), 0);
    assert_eq!(physical_coordinate(f64::INFINITY), 0);
    assert_eq!(physical_coordinate(f64::MAX), i32::MAX);
}

#[test]
fn main_menu_controls_map_to_distinct_destination_actions() {
    let (_ui, mut callbacks) = menu_ui();
    let cases = [
        ("ButtonSkirmish", MainMenuCommand::SelectSkirmish),
        ("ButtonReplay", MainMenuCommand::SelectReplay),
        ("ButtonLoadGame", MainMenuCommand::SelectLoadGame),
        ("ButtonCredits", MainMenuCommand::SelectCredits),
        ("ButtonOptions", MainMenuCommand::OpenOptions),
        ("ButtonOnline", MainMenuCommand::SelectOnline),
        ("ButtonNetwork", MainMenuCommand::SelectNetwork),
    ];
    for (control, expected) in cases {
        let name = format!("MainMenu.wnd:{control}");
        let id = callbacks
            .window_names
            .iter()
            .find_map(|(id, value)| (value == &name).then_some(*id))
            .expect("registered menu control");
        callbacks.enqueue_for_window(id, GadgetMessage::Selected);
        assert_eq!(callbacks.take_commands(), vec![expected]);
    }
}

#[test]
fn main_menu_faction_hover_starts_and_reverses_configured_transitions() {
    let (_ui, mut callbacks) = menu_ui();
    let cases = [
        (
            "ButtonChallenge",
            MainMenuCommand::HoverTraining,
            MainMenuCommand::LeaveTraining,
        ),
        (
            "ButtonSkirmish",
            MainMenuCommand::HoverSkirmish,
            MainMenuCommand::LeaveSkirmish,
        ),
        (
            "ButtonUSA",
            MainMenuCommand::HoverUsa,
            MainMenuCommand::LeaveUsa,
        ),
        (
            "ButtonGLA",
            MainMenuCommand::HoverGla,
            MainMenuCommand::LeaveGla,
        ),
        (
            "ButtonChina",
            MainMenuCommand::HoverChina,
            MainMenuCommand::LeaveChina,
        ),
    ];
    for (control, entering, leaving) in cases {
        let name = format!("MainMenu.wnd:{control}");
        let id = callbacks
            .window_names
            .iter()
            .find_map(|(id, value)| (value == &name).then_some(*id))
            .expect("registered faction button");
        assert_eq!(
            callbacks.system(id, "", WindowSystemMessage::MouseEntered),
            WindowCallbackResult::Handled
        );
        assert_eq!(callbacks.take_commands(), vec![entering]);
        callbacks.system(id, "", WindowSystemMessage::MouseLeft);
        assert_eq!(callbacks.take_commands(), vec![leaving]);
    }
}

#[test]
fn faction_hover_activates_the_registered_transition_group() {
    let (mut ui, mut callbacks) = menu_ui();
    let name = "MainMenu.wnd:ButtonSkirmish";
    let id = callbacks
        .window_names
        .iter()
        .find_map(|(id, value)| (value == name).then_some(*id))
        .expect("skirmish control");
    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "MainMenuFactionSkirmish".to_owned(),
        fire_once: false,
        windows: vec![UiTransitionWindowDefinition {
            window_name: name.to_owned(),
            style: UiTransitionStyle::Flash,
            frame_delay: 0,
        }],
    });

    callbacks.system(id, "", WindowSystemMessage::MouseEntered);
    apply_main_menu_commands(
        &mut ui,
        &mut callbacks,
        &VirtualFileSystem::default(),
        PhysicalSize::new(800, 600),
        &GameText::new(),
    );
    ui.advance_transitions(1.0);
    let visual = ui.transition_visual(id).expect("active faction flash");
    assert!(visual.flash_fill_alpha > 0.0);
    assert!(visual.flash_border_alpha > 0.0);

    callbacks.system(id, "", WindowSystemMessage::MouseLeft);
    apply_main_menu_commands(
        &mut ui,
        &mut callbacks,
        &VirtualFileSystem::default(),
        PhysicalSize::new(800, 600),
        &GameText::new(),
    );
    ui.advance_transitions(1.0);
    assert!(ui.transition_visual(id).is_none());
}

#[test]
fn registered_tooltip_callbacks_return_dynamic_text_and_fallback_to_localized_labels() {
    let (_ui, mut callbacks) = menu_ui();
    let id = *callbacks.window_names.keys().next().expect("test window");
    callbacks.register_tooltip_callback("MainMenuDynamicHint", "Choose a command");
    assert_eq!(
        callbacks.tooltip(id, "mainmenudynamichint", "Static label"),
        Some("Choose a command".to_owned())
    );
    assert_eq!(
        callbacks.tooltip(id, "UnregisteredHint", "Localized fallback"),
        Some("Localized fallback".to_owned())
    );
    callbacks.register_tooltip_callback("SuppressHint", "");
    assert_eq!(
        callbacks.tooltip(id, "SuppressHint", "Do not show"),
        Some(String::new())
    );
}
