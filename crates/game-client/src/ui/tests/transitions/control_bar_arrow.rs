use super::*;

#[test]
#[allow(clippy::too_many_lines)]
fn control_bar_arrow_uses_the_live_general_button_bounds_and_fades_after_frame_sixteen() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();

    let mut general_button = window(
        "ControlBar.wnd:ButtonGeneral",
        WindowType::PushButton,
        "",
        "",
        "",
    );
    general_button.rect = sage_ui::ScreenRect {
        x: 300,
        y: 320,
        width: 100,
        height: 30,
        creation_width: 800,
        creation_height: 600,
    };

    ui.load_layout(&layout(vec![general_button]), &mut recorder);
    let button_id = ui
        .window_manager()
        .find_window("ControlBar.wnd:ButtonGeneral")
        .expect("the live ControlBar General button is retained");
    ui.set_control_bar_arrow_image(Some(
        ControlBarArrowImage::new("GeneralArrow", 32, 48)
            .expect("non-empty mapped images have positive dimensions"),
    ));

    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "ControlBarArrow".to_owned(),
        fire_once: false,
        windows: vec![transition(
            "ControlBar.wnd:ButtonGeneral",
            UiTransitionStyle::ControlBarArrow,
            0,
        )],
    });
    ui.set_transition_group("ControlBarArrow", true);
    let initial = ui
        .transition_visual(button_id)
        .and_then(|visual| visual.control_bar_arrow)
        .expect("the native transition draws frame zero immediately");
    assert_eq!(initial.bounds.y, -28);
    assert_eq!(initial.alpha, 1.0);
    ui.advance_transitions(1.0);

    let first = ui
        .transition_visual(button_id)
        .and_then(|visual| visual.control_bar_arrow)
        .expect("the arrow overlay is initialized from the live button bounds");
    assert_eq!(
        first.bounds,
        WindowBounds {
            x: 334,
            y: -8,
            width: 32,
            height: 48,
        }
    );
    assert_eq!(first.alpha, 1.0);

    let mut images = MappedImageCollection::default();
    images
        .insert(
            MappedImage::new(
                "GeneralArrow",
                "ui/general-arrow.tga",
                [32, 48],
                ImageRect {
                    left: 0,
                    top: 0,
                    right: 32,
                    bottom: 48,
                },
                MappedImageStatus::default(),
            )
            .unwrap(),
        )
        .unwrap();
    let batches = ui
        .build_sprite_batches(&images)
        .expect("the ControlBarArrow overlay is appended after ordinary WND batches");
    assert_eq!(
        batches
            .iter()
            .map(|batch| batch.batch.quad_count())
            .sum::<usize>(),
        1
    );

    ui.advance_transitions(15.0);
    let travelling = ui
        .transition_visual(button_id)
        .and_then(|visual| visual.control_bar_arrow)
        .expect("the arrow remains visible through the sixteen travel frames");
    assert_eq!(travelling.bounds.y, 272);
    assert_eq!(travelling.alpha, 1.0);

    ui.advance_transitions(1.0);
    let fading = ui
        .transition_visual(button_id)
        .and_then(|visual| visual.control_bar_arrow)
        .expect("the final six frames fade the arrow");
    assert!((fading.alpha - 5.0 / 6.0).abs() < 0.001);

    ui.advance_transitions(4.0);
    let final_fade = ui
        .transition_visual(button_id)
        .and_then(|visual| visual.control_bar_arrow)
        .expect("frame twenty-one is the final visible fade frame");
    assert!((final_fade.alpha - 1.0 / 6.0).abs() < 0.001);

    ui.advance_transitions(1.0);
    assert!(
        ui.transition_visual(button_id)
            .and_then(|visual| visual.control_bar_arrow)
            .is_none(),
        "the transition retires after the twenty-two frame sequence"
    );
}

#[test]
fn control_bar_arrow_is_disabled_without_a_mapped_image_or_live_button() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();

    let button = window(
        "ControlBar.wnd:ButtonGeneral",
        WindowType::PushButton,
        "",
        "",
        "",
    );
    ui.load_layout(&layout(vec![button]), &mut recorder);

    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "ArrowWithoutImage".to_owned(),
        fire_once: false,
        windows: vec![transition(
            "ControlBar.wnd:ButtonGeneral",
            UiTransitionStyle::ControlBarArrow,
            0,
        )],
    });
    ui.set_transition_group("ArrowWithoutImage", true);
    ui.advance_transitions(1.0);

    let button_id = ui
        .window_manager()
        .find_window("ControlBar.wnd:ButtonGeneral")
        .unwrap();
    assert!(
        ui.transition_visual(button_id)
            .and_then(|visual| visual.control_bar_arrow)
            .is_none()
    );
}
