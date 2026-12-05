use super::*;
use sage_ui::{
    ColorRgba, DrawData, FontConfiguration, FontKey, FontLibrary, FontMetrics, GadgetKey,
    GadgetKeyState, GlyphAtlasBuilder, GlyphBitmap, ImageRect, LayoutCallbackPhase, MappedImage,
    MappedImageCollection, MappedImageStatus, MouseButton, WindowCallbacks,
    WindowCallbackResult, WindowInputEvent, WindowSystemMessage, WindowType, ScreenRect,
    WindowDefinition,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum RecordedEvent {
    System(String, WindowSystemMessage),
    Input(String, WindowInputEvent),
    Draw(String),
    Layout(String, LayoutCallbackPhase),
    Gadget(WindowId, GadgetMessage),
}

#[derive(Default)]
struct Recorder {
    events: Vec<RecordedEvent>,
}

impl WindowCallbackDispatcher for Recorder {
    fn system(
        &mut self,
        _window: WindowId,
        callback: &str,
        message: WindowSystemMessage,
    ) -> WindowCallbackResult {
        self.events
            .push(RecordedEvent::System(callback.to_owned(), message));
        match message {
            WindowSystemMessage::FocusChanged(true) => WindowCallbackResult::WantsFocus(true),
            _ => WindowCallbackResult::Handled,
        }
    }

    fn input(
        &mut self,
        _window: WindowId,
        callback: &str,
        event: WindowInputEvent,
    ) -> WindowCallbackResult {
        self.events
            .push(RecordedEvent::Input(callback.to_owned(), event));
        WindowCallbackResult::Handled
    }

    fn draw(&mut self, _window: WindowId, callback: &str) {
        self.events.push(RecordedEvent::Draw(callback.to_owned()));
    }

    fn layout(
        &mut self,
        _layout: WindowLayoutId,
        callback: &str,
        phase: LayoutCallbackPhase,
    ) {
        self.events
            .push(RecordedEvent::Layout(callback.to_owned(), phase));
    }
}

impl GameClientUiDispatcher for Recorder {
    fn gadget_message(&mut self, window: WindowId, message: GadgetMessage) {
        self.events.push(RecordedEvent::Gadget(window, message));
    }
}

fn window(
    name: &str,
    kind: WindowType,
    system: &str,
    input: &str,
    draw: &str,
) -> WindowDefinition {
    WindowDefinition {
        type_name: kind.name().to_owned(),
        window_type: Some(kind),
        name: name.to_owned(),
        status: WindowStatus::ACTIVE | WindowStatus::ENABLED,
        style: kind.base_style(),
        rect: ScreenRect {
            x: 10,
            y: 10,
            width: 120,
            height: 24,
            creation_width: 800,
            creation_height: 600,
        },
        text_label: format!("GUI:{name}"),
        tooltip_label: String::new(),
        tooltip_delay: 0,
        font: None,
        text_colors: None,
        enabled_draw: Vec::new(),
        disabled_draw: Vec::new(),
        hilite_draw: Vec::new(),
        callbacks: WindowCallbacks {
            system: system.to_owned(),
            input: input.to_owned(),
            draw: draw.to_owned(),
            ..WindowCallbacks::default()
        },
        children: Vec::new(),
    }
}

fn layout(windows: Vec<WindowDefinition>) -> LayoutScript {
    LayoutScript {
        version: 1,
        init: "LayoutInit".to_owned(),
        update: "LayoutUpdate".to_owned(),
        shutdown: "LayoutShutdown".to_owned(),
        windows,
        ..LayoutScript::default()
    }
}

#[test]
fn runtime_forwards_layout_window_and_draw_lifecycle() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let parsed = layout(vec![window(
        "Button",
        WindowType::PushButton,
        "ButtonSystem",
        "ButtonInput",
        "ButtonDraw",
    )]);

    let layout_id = ui.load_layout(&parsed, &mut recorder);
    let root = ui.window_manager().layout_roots(layout_id).unwrap()[0];
    assert!(recorder.events.contains(&RecordedEvent::Layout(
        "LayoutInit".to_owned(),
        LayoutCallbackPhase::Initialize,
    )));
    assert!(recorder.events.contains(&RecordedEvent::System(
        "ButtonSystem".to_owned(),
        WindowSystemMessage::Created,
    )));

    ui.draw(&mut recorder);
    assert!(recorder
        .events
        .contains(&RecordedEvent::Draw("ButtonDraw".to_owned())));
    ui.update(&mut recorder);
    assert!(recorder.events.contains(&RecordedEvent::Layout(
        "LayoutUpdate".to_owned(),
        LayoutCallbackPhase::Update,
    )));

    ui.destroy_layout(layout_id, &mut recorder)
        .expect("destroy layout");
    ui.update(&mut recorder);
    assert!(recorder.events.contains(&RecordedEvent::Layout(
        "LayoutShutdown".to_owned(),
        LayoutCallbackPhase::Shutdown,
    )));
    assert!(ui.window_manager().window(root).is_none());
}

#[test]
fn mouse_routing_uses_manager_hit_testing_grabs_and_named_input_callbacks() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(
        &layout(vec![window(
            "Button",
            WindowType::PushButton,
            "",
            "ButtonInput",
            "",
        )]),
        &mut recorder,
    );
    let root = ui.window_manager().layout_roots(layout_id).unwrap()[0];
    assert_eq!(ui.hit_test(WindowPoint::new(20, 20)), Some(root));

    assert!(ui.process_mouse(
        MouseEvent::ButtonDown {
            position: WindowPoint::new(20, 20),
            button: MouseButton::Left,
        },
        &mut recorder,
    ).expect("route button down"));
    assert!(ui.process_mouse(
        MouseEvent::ButtonUp {
            position: WindowPoint::new(20, 20),
            button: MouseButton::Left,
        },
        &mut recorder,
    ).expect("route button up"));
    assert!(recorder.events.iter().any(|event| matches!(
        event,
        RecordedEvent::Input(
            callback,
            WindowInputEvent::MouseButtonDown {
                button: MouseButton::Left,
                ..
            }
        ) if callback == "ButtonInput"
    )));
}


#[test]
fn mouse_events_update_checkbox_hover_and_selection_without_manual_gadget_calls() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(
        &layout(vec![window(
            "Check",
            WindowType::CheckBox,
            "",
            "",
            "",
        )]),
        &mut recorder,
    );
    let checkbox = ui.window_manager().layout_roots(layout_id).unwrap()[0];

    ui.process_mouse(
        MouseEvent::Moved {
            position: WindowPoint::new(20, 20),
        },
        &mut recorder,
    ).expect("pointer enter");
    assert!(ui.window_manager().gadget(checkbox).unwrap().is_hovered());

    ui.process_mouse(
        MouseEvent::ButtonDown {
            position: WindowPoint::new(20, 20),
            button: MouseButton::Left,
        },
        &mut recorder,
    ).expect("checkbox down");
    ui.process_mouse(
        MouseEvent::ButtonUp {
            position: WindowPoint::new(20, 20),
            button: MouseButton::Left,
        },
        &mut recorder,
    ).expect("checkbox up");

    assert_eq!(
        ui.window_manager().gadget(checkbox).unwrap().is_checked(),
        Some(true)
    );
    assert!(recorder.events.contains(&RecordedEvent::Gadget(
        checkbox,
        GadgetMessage::Selected,
    )));
}

#[test]
fn gadget_messages_reach_shell_and_focus_requests_use_registered_tab_order() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let first = window("First", WindowType::PushButton, "FocusSystem", "", "");
    let second = window("Second", WindowType::PushButton, "FocusSystem", "", "");
    let layout_id = ui.load_layout(&layout(vec![first, second]), &mut recorder);
    let roots = ui.window_manager().layout_roots(layout_id).unwrap().to_vec();
    ui.register_tab_order(&roots).expect("register tab order");
    assert!(ui.set_focus(Some(roots[0]), &mut recorder).unwrap());

    let down = ui.process_gadget_input(
        roots[0],
        GadgetInput::LeftButtonDown {
            position: WindowPoint::new(20, 20),
        },
        &mut recorder,
    ).unwrap();
    assert!(down.is_empty());

    let selected = ui.process_gadget_input(
        roots[0],
        GadgetInput::LeftButtonUp {
            position: WindowPoint::new(20, 20),
        },
        &mut recorder,
    ).unwrap();
    assert_eq!(selected, vec![GadgetMessage::Selected]);
    assert!(recorder.events.contains(&RecordedEvent::Gadget(
        roots[0],
        GadgetMessage::Selected,
    )));

    let focus = ui.process_gadget_input(
        roots[0],
        GadgetInput::Key {
            key: GadgetKey::FocusNext,
            state: GadgetKeyState::Down,
        },
        &mut recorder,
    ).unwrap();
    assert_eq!(focus, vec![GadgetMessage::FocusNext]);
    assert_eq!(ui.window_manager().keyboard_focus(), Some(roots[1]));
    assert!(recorder.events.contains(&RecordedEvent::Gadget(
        roots[0],
        GadgetMessage::FocusNext,
    )));
}

#[test]
fn mouse_wheel_routes_to_list_box_gadget_and_named_callback() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(
        &layout(vec![window(
            "List",
            WindowType::ScrollListBox,
            "",
            "ListInput",
            "",
        )]),
        &mut recorder,
    );
    let list = ui.window_manager().layout_roots(layout_id).unwrap()[0];
    let gadget = ui.window_manager_mut().gadget_mut(list).unwrap();
    gadget
        .set_list_box_config(sage_ui::ListBoxConfig {
            visible_rows: 1,
            ..sage_ui::ListBoxConfig::default()
        })
        .expect("list config");
    for item in ["zero", "one", "two"] {
        gadget.add_list_box_item(item).expect("append");
    }

    assert!(ui
        .process_mouse(
            MouseEvent::Wheel {
                position: WindowPoint::new(20, 20),
                delta: -1,
            },
            &mut recorder,
        )
        .expect("route wheel"));
    assert_eq!(ui.window_manager().gadget(list).unwrap().list_box_scroll_offset(), Some(1));
    assert!(recorder.events.contains(&RecordedEvent::Input(
        "ListInput".to_owned(),
        WindowInputEvent::MouseWheel {
            position: WindowPoint::new(20, 20),
            delta: -1,
        },
    )));
    assert!(recorder.events.contains(&RecordedEvent::Gadget(
        list,
        GadgetMessage::ListScrolled { offset: 1 },
    )));
}

#[test]
fn focused_keyboard_and_text_input_reach_the_retained_gadget() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(
        &layout(vec![window(
            "Entry",
            WindowType::EntryField,
            "EntrySystem",
            "",
            "",
        )]),
        &mut recorder,
    );
    let entry = ui.window_manager().layout_roots(layout_id).unwrap()[0];
    ui.set_focus(Some(entry), &mut recorder).expect("focus entry");

    assert_eq!(
        ui.process_focused_text_character('x', &mut recorder).expect("type"),
        vec![GadgetMessage::TextChanged]
    );
    assert_eq!(
        ui.process_focused_gadget_key(GadgetKey::Backspace, GadgetKeyState::Down, &mut recorder)
            .expect("backspace"),
        vec![GadgetMessage::TextChanged]
    );
    assert_eq!(
        ui.commit_focused_text(&mut recorder).expect("commit"),
        vec![GadgetMessage::TextCommitted]
    );
    assert!(ui.process_focused_text_character('y', &mut recorder).unwrap().contains(&GadgetMessage::TextChanged));
}

#[test]
fn ui_sprite_batch_draws_window_fill_and_border_and_skips_hidden_windows() {
    let mut definition = window("Panel", WindowType::User, "", "", "");
    definition.status.insert(WindowStatus::BORDER);
    definition.enabled_draw.push(DrawData {
        image: "NoImage".to_owned(),
        color: ColorRgba::new(24, 32, 48, 255),
        border_color: ColorRgba::new(220, 200, 160, 255),
    });
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(&layout(vec![definition]), &mut recorder);
    let panel = ui.window_manager().layout_roots(layout_id).unwrap()[0];

    let batch = ui.build_sprite_batch().expect("build window sprites");
    assert_eq!(batch.quad_count(), 5);

    ui.window_manager_mut()
        .set_hidden(panel, true)
        .expect("hide panel");
    assert_eq!(
        ui.build_sprite_batch()
            .expect("build sprites without hidden panel")
            .quad_count(),
        0
    );
}

#[test]
fn mapped_image_batches_preserve_atlas_texture_and_border_order() {
    let mut panel = window("Panel", WindowType::User, "", "", "");
    panel.status.insert(WindowStatus::BORDER);
    panel.enabled_draw.push(DrawData {
        image: "PanelImage".to_owned(),
        color: ColorRgba::new(255, 255, 255, 255),
        border_color: ColorRgba::new(220, 200, 160, 255),
    });
    let mut images = MappedImageCollection::default();
    images
        .insert(
            MappedImage::new(
                "PanelImage",
                "textures/panel.tga",
                [128, 64],
                ImageRect {
                    left: 32,
                    top: 8,
                    right: 96,
                    bottom: 40,
                },
                MappedImageStatus::ROTATED_90_CLOCKWISE,
            )
            .expect("mapped image"),
        )
        .expect("insert mapped image");

    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    ui.load_layout(&layout(vec![panel]), &mut recorder);

    let batches = ui.build_sprite_batches(&images).expect("build batches");
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].texture.as_deref(), Some("textures/panel.tga"));
    assert_eq!(batches[0].batch.quad_count(), 1);
    assert_eq!(batches[1].texture, None);
    assert_eq!(batches[1].batch.quad_count(), 4);
}

#[test]
fn WND_labels_are_batched_from_registered_glyph_atlases() {
    let key = FontKey::new("Arial", 12, false).expect("font key");
    let atlas = GlyphAtlasBuilder::new(16, 16, 1)
        .build(
            key.clone(),
            FontMetrics {
                ascent: 3.0,
                descent: 1.0,
                line_gap: 0.0,
            },
            &[GlyphBitmap {
                character: '?',
                width: 2,
                height: 2,
                coverage: vec![255; 4],
                advance: 3.0,
                bearing_x: 0.0,
                bearing_y: 2.0,
            }],
        )
        .expect("glyph atlas");
    let mut fonts = FontLibrary::default();
    fonts.register(atlas).expect("register atlas");
    let mut configuration = FontConfiguration::default();
    configuration.default_window_font = key;

    let mut panel = window("Panel", WindowType::User, "", "", "");
    panel.text_label = "Panel".to_owned();
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    ui.load_layout(&layout(vec![panel]), &mut recorder);

    let batches = ui
        .build_sprite_batches_with_fonts(
            &MappedImageCollection::default(),
            &fonts,
            &configuration,
            [800, 600],
        )
        .expect("build text batches");
    assert_eq!(batches.len(), 1);
    assert!(batches[0]
        .texture
        .as_deref()
        .is_some_and(|texture| texture.starts_with("__ui_fonts/")));
    assert_eq!(batches[0].batch.quad_count(), 5);
}

#[test]
fn key_routing_without_focus_is_ignored() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    assert!(!ui.process_key(0, 1, &mut recorder));
    assert!(!ui.process_key(13, 1, &mut recorder));
    assert!(recorder.events.is_empty());
}
