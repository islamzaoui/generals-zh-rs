use super::*;

#[test]
#[allow(clippy::too_many_lines)]
fn main_menu_scale_up_moves_disabled_art_to_the_grow_marker_and_swaps_visibility() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();

    let mut button = window(
        "MainMenu.wnd:ButtonSinglePlayer",
        WindowType::PushButton,
        "",
        "",
        "",
    );
    button.rect = sage_ui::ScreenRect {
        x: 100,
        y: 100,
        width: 80,
        height: 20,
        creation_width: 800,
        creation_height: 600,
    };
    button.disabled_draw.push(DrawData {
        image: "MainMenuButtonDisabled".to_owned(),
        color: ColorRgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
        border_color: ColorRgba::default(),
    });

    let mut grow_marker = window("MainMenu.wnd:WinGrowMarker", WindowType::User, "", "", "");
    grow_marker.status.insert(WindowStatus::HIDDEN);
    grow_marker.enabled_draw.push(DrawData {
        image: "MarkerPlaceholder".to_owned(),
        color: ColorRgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
        border_color: ColorRgba::default(),
    });
    grow_marker.rect = sage_ui::ScreenRect {
        x: 400,
        y: 300,
        width: 200,
        height: 80,
        creation_width: 800,
        creation_height: 600,
    };

    let layout_id = ui.load_layout(&layout(vec![button, grow_marker]), &mut recorder);
    let manager = ui.window_manager();
    let button_id = manager
        .find_window("MainMenu.wnd:ButtonSinglePlayer")
        .expect("source button is retained");
    let marker_id = manager
        .find_window("MainMenu.wnd:WinGrowMarker")
        .expect("grow marker is retained");
    let _source_bounds = manager.bounds(button_id).unwrap();
    let _target_bounds = manager.bounds(marker_id).unwrap();
    assert_eq!(
        layout_id.get(),
        manager.window(button_id).unwrap().layout().get()
    );

    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "MainMenuGrow".to_owned(),
        fire_once: false,
        windows: vec![transition(
            "MainMenu.wnd:ButtonSinglePlayer",
            UiTransitionStyle::MainMenuScaleUp,
            0,
        )],
    });
    ui.set_transition_group("MainMenuGrow", true);
    assert_eq!(
        ui.transition_draw_overrides
            .get(&marker_id)
            .map(|draw| draw.image.as_str()),
        Some("MainMenuButtonDisabled"),
        "the grow marker adopts the source button's disabled artwork"
    );
    assert!(!ui.window_manager().is_hidden(button_id));
    assert!(ui.window_manager().is_hidden(marker_id));

    ui.advance_transitions(1.0);
    assert!(ui.window_manager().is_hidden(button_id));
    assert!(ui.window_manager().is_hidden(marker_id));
    let grow = ui
        .transition_visual(button_id)
        .and_then(|visual| visual.main_menu_grow)
        .expect("grow artwork is presented between the source and marker bounds");
    assert_eq!(
        grow.source_bounds,
        WindowBounds {
            x: 100,
            y: 100,
            width: 80,
            height: 20
        }
    );
    assert_eq!(
        grow.target_bounds,
        WindowBounds {
            x: 400,
            y: 300,
            width: 200,
            height: 80
        }
    );
    assert!((grow.progress - 0.2).abs() < 0.001);

    let batches = ui
        .build_sprite_batches(&MappedImageCollection::default())
        .expect("disabled artwork is drawable even while the source window is hidden");
    assert_eq!(
        batches
            .iter()
            .map(|batch| batch.batch.quad_count())
            .sum::<usize>(),
        1
    );

    ui.advance_transitions(4.0);
    assert!(ui.transition_visual(button_id).is_none());
    assert!(ui.window_manager().is_hidden(button_id));
    assert!(!ui.window_manager().is_hidden(marker_id));

    ui.reverse_transition_group("MainMenuGrow");
    ui.advance_transitions(1.0);
    assert!(ui.window_manager().is_hidden(marker_id));
    assert!(
        ui.transition_visual(button_id)
            .and_then(|visual| visual.main_menu_grow)
            .is_some(),
        "the reverse pass draws the grow image while both source windows stay hidden"
    );
    ui.advance_transitions(4.0);
    assert!(ui.transition_visual(button_id).is_none());
    assert!(ui.window_manager().is_hidden(marker_id));
}
