use super::*;

fn draw(image: &str) -> DrawData {
    DrawData {
        image: image.to_owned(),
        color: ColorRgba {
            r: 255,
            g: 255,
            b: 255,
            a: 255,
        },
        border_color: ColorRgba::default(),
    }
}

fn set_rect(definition: &mut WindowDefinition, rect: [i32; 4]) {
    definition.rect = sage_ui::ScreenRect {
        x: rect[0],
        y: rect[1],
        width: rect[2],
        height: rect[3],
        creation_width: 800,
        creation_height: 600,
    };
}

#[test]
#[allow(clippy::too_many_lines)]
fn medium_scale_up_interpolates_enabled_art_toward_the_medium_sibling() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();

    let mut source = window(
        "MainMenu.wnd:ButtonSinglePlayer",
        WindowType::PushButton,
        "",
        "",
        "",
    );
    set_rect(&mut source, [100, 100, 80, 20]);
    source.enabled_draw.push(draw("SinglePlayerEnabled"));

    let mut medium = window(
        "MainMenu.wnd:ButtonSinglePlayerMedium",
        WindowType::User,
        "",
        "",
        "",
    );
    medium.status.insert(WindowStatus::HIDDEN);
    set_rect(&mut medium, [400, 300, 200, 80]);
    medium.enabled_draw.push(draw("MediumPlaceholder"));

    let layout_id = ui.load_layout(&layout(vec![source, medium]), &mut recorder);
    let source_id = ui
        .window_manager()
        .find_window("MainMenu.wnd:ButtonSinglePlayer")
        .expect("source button");
    let medium_id = ui
        .window_manager()
        .find_window("MainMenu.wnd:ButtonSinglePlayerMedium")
        .expect("medium sibling");
    assert_eq!(
        ui.window_manager().bounds(source_id),
        Some(WindowBounds {
            x: 100,
            y: 100,
            width: 80,
            height: 20
        })
    );
    assert_eq!(
        ui.window_manager().bounds(medium_id),
        Some(WindowBounds {
            x: 400,
            y: 300,
            width: 200,
            height: 80
        })
    );
    assert_eq!(
        layout_id.get(),
        ui.window_manager()
            .window(source_id)
            .unwrap()
            .layout()
            .get()
    );

    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "MediumScale".to_owned(),
        fire_once: false,
        windows: vec![transition(
            "MainMenu.wnd:ButtonSinglePlayer",
            UiTransitionStyle::MainMenuMediumScaleUp,
            0,
        )],
    });
    ui.set_transition_group("MediumScale", true);
    assert!(!ui.window_manager().is_hidden(source_id));
    assert!(ui.window_manager().is_hidden(medium_id));

    ui.advance_transitions(1.0);
    assert!(ui.window_manager().is_hidden(source_id));
    assert!(ui.window_manager().is_hidden(medium_id));
    let visual = ui
        .transition_visual(source_id)
        .and_then(|visual| visual.main_menu_grow)
        .expect("medium image is animated");
    assert!(visual.centered);
    assert!(!visual.disabled_art);
    assert!((visual.progress - 1.0 / 3.0).abs() < 0.001);

    let bounds = ui
        .build_sprite_batches(&MappedImageCollection::default())
        .expect("medium source image draws while its source is hidden");
    assert_eq!(
        bounds
            .iter()
            .map(|batch| batch.batch.quad_count())
            .sum::<usize>(),
        1
    );

    ui.advance_transitions(2.0);
    assert!(ui.window_manager().is_hidden(source_id));
    assert!(!ui.window_manager().is_hidden(medium_id));
    assert!(ui.transition_visual(source_id).is_none());

    ui.reverse_transition_group("MediumScale");
    ui.advance_transitions(1.0);
    assert!(ui.window_manager().is_hidden(source_id));
    assert!(ui.window_manager().is_hidden(medium_id));
    assert!(
        ui.transition_visual(source_id)
            .and_then(|visual| visual.main_menu_grow)
            .is_some()
    );
    ui.advance_transitions(2.0);
    assert!(!ui.window_manager().is_hidden(source_id));
    assert!(ui.window_manager().is_hidden(medium_id));
}

#[test]
fn small_scale_down_copies_enabled_art_and_contracts_toward_the_small_sibling() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();

    let mut source = window(
        "MainMenu.wnd:ButtonSinglePlayer",
        WindowType::PushButton,
        "",
        "",
        "",
    );
    set_rect(&mut source, [400, 300, 200, 80]);
    source.enabled_draw.push(draw("SinglePlayerEnabled"));

    let mut small = window(
        "MainMenu.wnd:ButtonSinglePlayerSmall",
        WindowType::User,
        "",
        "",
        "",
    );
    small.status.insert(WindowStatus::HIDDEN);
    set_rect(&mut small, [100, 100, 80, 20]);
    small.enabled_draw.push(draw("SmallPlaceholder"));

    let _layout_id = ui.load_layout(&layout(vec![source, small]), &mut recorder);
    let source_id = ui
        .window_manager()
        .find_window("MainMenu.wnd:ButtonSinglePlayer")
        .expect("source button");
    let small_id = ui
        .window_manager()
        .find_window("MainMenu.wnd:ButtonSinglePlayerSmall")
        .expect("small sibling");

    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "SmallScale".to_owned(),
        fire_once: false,
        windows: vec![transition(
            "MainMenu.wnd:ButtonSinglePlayer",
            UiTransitionStyle::MainMenuSmallScaleDown,
            0,
        )],
    });
    ui.set_transition_group("SmallScale", true);
    assert_eq!(
        ui.transition_draw_overrides
            .get(&small_id)
            .map(|draw| draw.image.as_str()),
        Some("SinglePlayerEnabled"),
        "the small sibling uses the source button's enabled artwork"
    );

    ui.advance_transitions(1.0);
    assert!(ui.window_manager().is_hidden(source_id));
    assert!(ui.window_manager().is_hidden(small_id));
    let visual = ui
        .transition_visual(source_id)
        .and_then(|visual| visual.main_menu_grow)
        .expect("small image is animated");
    assert!(visual.centered);
    assert!(!visual.disabled_art);
    assert!((visual.progress - 1.0 / 6.0).abs() < 0.001);
    let batches = ui
        .build_sprite_batches(&MappedImageCollection::default())
        .expect("enabled source image draws during the shrink");
    assert_eq!(
        batches
            .iter()
            .map(|batch| batch.batch.quad_count())
            .sum::<usize>(),
        1
    );

    ui.advance_transitions(5.0);
    assert!(ui.window_manager().is_hidden(source_id));
    assert!(!ui.window_manager().is_hidden(small_id));
    assert!(ui.transition_visual(source_id).is_none());

    ui.reverse_transition_group("SmallScale");
    ui.advance_transitions(1.0);
    assert!(ui.window_manager().is_hidden(source_id));
    assert!(ui.window_manager().is_hidden(small_id));
    ui.advance_transitions(5.0);
    assert!(!ui.window_manager().is_hidden(source_id));
    assert!(ui.window_manager().is_hidden(small_id));
}
