use super::*;
use sage_ui::{MappedImageCollection, WindowBounds};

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
    // The authored two-frame delay means no visual is active until frame 2.
    assert!(ui.transition_visual(panel).is_none());

    ui.advance_transitions(2.0);
    assert_eq!(ui.transition_visual(panel).unwrap().opacity, 0.0);
    ui.advance_transitions(5.0);
    let faded = ui.transition_visual(panel).expect("active fade");
    assert!((faded.opacity - 0.5).abs() < 0.001);
    ui.advance_transitions(5.0);
    // The final frame restores the original WND, so no transition override remains.
    assert!(ui.transition_visual(panel).is_none());

    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "PanelScale".to_owned(),
        fire_once: false,
        windows: vec![transition("Panel", UiTransitionStyle::WindowScaleUp, 0)],
    });
    ui.set_transition_group("PanelScale", true);
    ui.advance_transitions(3.0);
    let scaled = ui.transition_visual(panel).expect("active scale");
    assert!((scaled.scale - 0.5).abs() < 0.001);
    ui.advance_transitions(3.0);
    // A completed transition no longer overrides the original window geometry.
    assert!(ui.transition_visual(panel).is_none());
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
    assert!((ui.transition_visual(panel).unwrap().scale - 4.0 / 6.0).abs() < 0.001);
    ui.reverse_transition_group("Forward");
    ui.advance_transitions(3.0);
    assert!((ui.transition_visual(panel).unwrap().scale - 1.0 / 6.0).abs() < 0.001);

    ui.set_transition_group("Back", false);
    ui.remove_transition_group("Back", false);
    assert!(ui.transition_visual(panel).is_some());
    ui.remove_transition_group("Forward", false);
    assert!(ui.transition_visual(panel).is_some());
    ui.advance_transitions(1.0);
    assert!(ui.transition_visual(panel).is_some());
    ui.advance_transitions(1.0);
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
        ..UiTransitionVisual::default()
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


#[test]
fn flash_transition_visuals_follow_the_authored_alpha_envelope() {
    let first = UiTransitionStyle::Flash.visual(1);
    assert!((first.flash_fill_alpha - 33.0 / 255.0).abs() < 0.001);
    assert!((first.flash_border_alpha - 100.0 / 255.0).abs() < 0.001);
    let peak = UiTransitionStyle::Flash.visual(3);
    assert!((peak.flash_fill_alpha - 99.0 / 255.0).abs() < 0.001);
    let last = UiTransitionStyle::Flash.visual(7);
    assert!((last.flash_fill_alpha - 10.0 / 255.0).abs() < 0.001);
    assert_eq!(UiTransitionStyle::Flash.visual(8), UiTransitionVisual::default());
}


#[test]
fn button_flash_transition_matches_upstream_frame_boundaries() {
    assert_eq!(UiTransitionStyle::ButtonFlash.frame_length(), 17);
    let first = UiTransitionStyle::ButtonFlash.visual(1);
    assert!((first.flash_fill_alpha - 75.0 / 255.0).abs() < 0.001);
    assert!((first.flash_border_alpha - 100.0 / 255.0).abs() < 0.001);
    assert_eq!(UiTransitionStyle::ButtonFlash.visual(8), UiTransitionVisual::default());
    let gradient = UiTransitionStyle::ButtonFlash.visual(11);
    assert_eq!(gradient.flash_fill_alpha, 0.0);
    assert!((gradient.flash_gradient_alpha - 100.0 / 255.0).abs() < 0.001);
    let tail = UiTransitionStyle::ButtonFlash.visual(16);
    assert!((tail.flash_gradient_alpha - 17.0 / 255.0).abs() < 0.001);
    assert_eq!(gradient.flash_border_alpha, 0.0);
    let final_frame = UiTransitionStyle::ButtonFlash.visual(16);
    assert_eq!(final_frame.flash_fill_alpha, 0.0);
    assert!((final_frame.flash_gradient_alpha - 17.0 / 255.0).abs() < 0.001);
    assert_eq!(
        UiTransitionStyle::ButtonFlash.visual(17),
        UiTransitionVisual::default()
    );
}


#[test]
fn screen_fade_and_full_fade_follow_distinct_upstream_envelopes() {
    assert_eq!(UiTransitionStyle::ScreenFade.frame_length(), 30);
    let midpoint = UiTransitionStyle::ScreenFade.visual(15);
    assert!((midpoint.screen_fade_alpha - 15.0 / 29.0).abs() < 0.001);
    assert_eq!(UiTransitionStyle::ScreenFade.visual(30).screen_fade_alpha, 1.0);
    assert!((UiTransitionStyle::FullFade.visual(5).full_fade_alpha - 1.0).abs() < 0.001);
    assert_eq!(UiTransitionStyle::FullFade.visual(10).full_fade_alpha, 0.0);
}


#[test]
fn text_type_reveals_glyphs_one_per_frame_then_restores_the_original_window() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(
        &layout(vec![window("Label", WindowType::StaticText, "Hello", "", "")]),
        &mut recorder,
    );
    let label = ui.window_manager().layout_roots(layout_id).unwrap()[0];
    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "TypeLabel".to_owned(),
        fire_once: true,
        windows: vec![transition("Label", UiTransitionStyle::TextType, 0)],
    });

    ui.set_transition_group("TypeLabel", true);
    let initial = ui.transition_visual(label).expect("text typing starts");
    assert!(initial.hide_window_content);
    assert_eq!(initial.text_reveal_characters, Some(0));

    ui.advance_transitions(1.0);
    assert_eq!(
        ui.transition_visual(label)
            .and_then(|visual| visual.text_reveal_characters),
        Some(1)
    );
    ui.advance_transitions(3.0);
    assert_eq!(
        ui.transition_visual(label)
            .and_then(|visual| visual.text_reveal_characters),
        Some(4)
    );
    ui.advance_transitions(30.0);
    // The original label returns after the reveal reaches its capped length.
    assert!(ui.transition_visual(label).is_none());
}


#[test]
fn count_up_transition_renders_bounded_numeric_values_and_restores_original_label() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let mut score_definition = window("Score", WindowType::StaticText, "", "", "");
    score_definition.text_label = "2500".to_owned();
    let layout_id = ui.load_layout(&layout(vec![score_definition]), &mut recorder);
    let score = ui.window_manager().layout_roots(layout_id).unwrap()[0];
    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "ScoreCountUp".to_owned(),
        fire_once: true,
        windows: vec![transition("Score", UiTransitionStyle::CountUp, 0)],
    });

    ui.set_transition_group("ScoreCountUp", true);
    let initial = ui.transition_visual(score).expect("count-up starts hidden");
    assert!(initial.hide_window_content);
    assert_eq!(initial.count_up_value, None);

    ui.advance_transitions(1.0);
    assert_eq!(
        ui.transition_visual(score).and_then(|visual| visual.count_up_value),
        Some(100)
    );
    ui.advance_transitions(4.0);
    assert_eq!(
        ui.transition_visual(score).and_then(|visual| visual.count_up_value),
        Some(500)
    );
    ui.advance_transitions(20.0);
    assert!(ui.transition_visual(score).is_none());
}


#[test]
fn text_on_frame_hides_and_restores_the_real_window_on_forward_and_reverse() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let mut definition = window("FrameWindow", WindowType::StaticText, "", "", "");
    definition.text_label = "Frame".to_owned();
    let layout_id = ui.load_layout(&layout(vec![definition]), &mut recorder);
    let frame_window = ui.window_manager().layout_roots(layout_id).unwrap()[0];

    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "FrameToggle".to_owned(),
        fire_once: false,
        windows: vec![transition("FrameWindow", UiTransitionStyle::TextOnFrame, 0)],
    });

    ui.set_transition_group("FrameToggle", true);
    assert!(ui.window_manager().is_hidden(frame_window));
    ui.advance_transitions(1.0);
    assert!(!ui.window_manager().is_hidden(frame_window));

    ui.reverse_transition_group("FrameToggle");
    ui.advance_transitions(1.0);
    assert!(ui.window_manager().is_hidden(frame_window));
}


#[test]
fn full_fade_draws_black_and_blue_envelope_and_restores_window_visibility() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(
        &layout(vec![window("Panel", WindowType::User, "", "", "")]),
        &mut recorder,
    );
    let panel = ui.window_manager().layout_roots(layout_id).unwrap()[0];
    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "PanelFullFade".to_owned(),
        fire_once: false,
        windows: vec![transition("Panel", UiTransitionStyle::FullFade, 0)],
    });

    ui.set_transition_group("PanelFullFade", true);
    assert!(ui.window_manager().is_hidden(panel));
    ui.advance_transitions(5.0);
    let midpoint = ui.transition_visual(panel).expect("full-fade midpoint");
    assert!((midpoint.full_fade_alpha - 1.0).abs() < 0.001);
    assert!(!ui.window_manager().is_hidden(panel));

    ui.advance_transitions(5.0);
    assert!(ui.transition_visual(panel).is_none());
    assert!(!ui.window_manager().is_hidden(panel));

    ui.reverse_transition_group("PanelFullFade");
    ui.advance_transitions(5.0);
    assert!(ui.window_manager().is_hidden(panel));
}


#[test]
fn screen_fade_remains_viewport_sized_after_window_transition_finishes() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(
        &layout(vec![window("Blackout", WindowType::User, "", "", "")]),
        &mut recorder,
    );
    let blackout = ui.window_manager().layout_roots(layout_id).unwrap()[0];
    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "ScreenFade".to_owned(),
        fire_once: false,
        windows: vec![transition("Blackout", UiTransitionStyle::ScreenFade, 0)],
    });

    ui.set_transition_group("ScreenFade", true);
    ui.advance_transitions(30.0);
    assert!((ui.screen_fade_alpha() - 1.0).abs() < 0.001);
    assert!(ui.transition_visual(blackout).is_none());

    let batches = ui
        .build_sprite_batches_for_viewport(&MappedImageCollection::default(), [800, 600])
        .expect("viewport transition batch");
    assert_eq!(batches.iter().map(|batch| batch.batch.quad_count()).sum::<usize>(), 1);

    ui.reverse_transition_group("ScreenFade");
    ui.advance_transitions(15.0);
    assert!((ui.screen_fade_alpha() - 15.0 / 29.0).abs() < 0.001);
}


#[test]
fn transition_audio_side_effects_are_emitted_on_the_authored_frames() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let mut score = window("Score", WindowType::StaticText, "2500", "", "");
    score.text_label = "2500".to_owned();
    let layout_id = ui.load_layout(
        &layout(vec![
            score,
            window("Reverse", WindowType::User, "", "", ""),
        ]),
        &mut recorder,
    );
    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "ScoreTick".to_owned(),
        fire_once: true,
        windows: vec![transition("Score", UiTransitionStyle::CountUp, 0)],
    });
    ui.set_transition_group("ScoreTick", true);
    ui.advance_transitions(1.0);
    assert_eq!(
        ui.take_transition_events(),
        vec![UiTransitionEvent::PlaySound("GUIScoreScreenTick")]
    );

    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "ReverseSound".to_owned(),
        fire_once: false,
        windows: vec![transition("Reverse", UiTransitionStyle::ReverseSound, 0)],
    });
    ui.set_transition_group("ReverseSound", true);
    ui.reverse_transition_group("ReverseSound");
    ui.advance_transitions(1.0);
    assert_eq!(
        ui.take_transition_events(),
        vec![UiTransitionEvent::PlaySound("GUITransitionFade")]
    );
}


#[test]
fn regular_and_score_scale_up_start_at_zero_and_advance_in_sixths() {
    for style in [UiTransitionStyle::WindowScaleUp, UiTransitionStyle::ScoreScaleUp] {
        assert_eq!(style.visual(0).scale, 0.0);
        assert!(style.visual(0).hide_window_content);
        assert!((style.visual(1).scale - 1.0 / 6.0).abs() < 0.001);
        assert!((style.visual(5).scale - 5.0 / 6.0).abs() < 0.001);
        assert_eq!(style.visual(6).scale, 1.0);
        assert!(!style.visual(6).hide_window_content);
    }
}


#[test]
fn count_up_reverses_the_displayed_value_ticks_and_hides_at_frame_zero() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let mut score_definition = window("Score", WindowType::StaticText, "", "", "");
    score_definition.text_label = "2500".to_owned();
    let layout_id = ui.load_layout(&layout(vec![score_definition]), &mut recorder);
    let score = ui.window_manager().layout_roots(layout_id).unwrap()[0];
    ui.register_transition_group(UiTransitionGroupDefinition {
        name: "ScoreCountUpReverse".to_owned(),
        fire_once: false,
        windows: vec![transition("Score", UiTransitionStyle::CountUp, 0)],
    });

    ui.set_transition_group("ScoreCountUpReverse", true);
    ui.advance_transitions(10.0);
    assert_eq!(
        ui.transition_visual(score).and_then(|visual| visual.count_up_value),
        Some(1000)
    );
    assert!(!ui.window_manager().is_hidden(score));

    ui.take_transition_events();
    ui.reverse_transition_group("ScoreCountUpReverse");
    ui.advance_transitions(1.0);
    assert_eq!(
        ui.transition_visual(score).and_then(|visual| visual.count_up_value),
        Some(900)
    );
    assert_eq!(
        ui.take_transition_events(),
        vec![UiTransitionEvent::PlaySound("GUIScoreScreenTick")]
    );

    ui.advance_transitions(9.0);
    assert!(ui.transition_visual(score).is_none());
    assert!(ui.window_manager().is_hidden(score));
}


#[test]
fn main_menu_scale_up_moves_disabled_art_to_the_grow_marker_and_swaps_visibility() {
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();

    let mut button = window(
        "MainMenu.wnd:ButtonSinglePlayer",
        WindowType::Button,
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

    let mut grow_marker = window(
        "MainMenu.wnd:WinGrowMarker",
        WindowType::User,
        "",
        "",
        "",
    );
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
    let source_bounds = manager.bounds(button_id).unwrap();
    let target_bounds = manager.bounds(marker_id).unwrap();
    assert_eq!(layout_id.get(), manager.window(button_id).unwrap().layout().get());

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
    assert!(!ui.window_manager().is_hidden(button_id));
    assert!(!ui.window_manager().is_hidden(marker_id));

    ui.advance_transitions(1.0);
    assert!(ui.window_manager().is_hidden(button_id));
    assert!(ui.window_manager().is_hidden(marker_id));
    let grow = ui
        .transition_visual(button_id)
        .and_then(|visual| visual.main_menu_grow)
        .expect("grow artwork is presented between the source and marker bounds");
    assert_eq!(grow.source_bounds, WindowBounds {
        x: 100, y: 100, width: 80, height: 20
    });
    assert_eq!(grow.target_bounds, WindowBounds {
        x: 400, y: 300, width: 200, height: 80
    });
    assert!((grow.progress - 0.2).abs() < 0.001);

    let batches = ui
        .build_sprite_batches(&MappedImageCollection::default())
        .expect("disabled artwork is drawable even while the source window is hidden");
    assert_eq!(
        batches.iter().map(|batch| batch.batch.quad_count()).sum::<usize>(),
        1
    );

    ui.advance_transitions(4.0);
    assert!(ui.transition_visual(button_id).is_none());
    assert!(ui.window_manager().is_hidden(button_id));
    assert!(!ui.window_manager().is_hidden(marker_id));

    ui.reverse_transition_group("MainMenuGrow");
    ui.advance_transitions(5.0);
    assert!(ui.transition_visual(button_id).is_none());
    assert!(ui.window_manager().is_hidden(marker_id));
}
