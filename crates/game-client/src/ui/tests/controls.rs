use super::*;
use sage_ui::{ComboBoxConfig, ListBoxConfig, TabControlConfig};

#[test]
#[allow(clippy::too_many_lines)]
fn retained_gadgets_emit_visuals_for_their_mutable_states() {
    let mut tab = window("Tabs", WindowType::TabControl, "", "", "");
    tab.rect.width = 160;
    tab.rect.height = 90;
    tab.children = vec![
        window("Tabs:PaneOne", WindowType::User, "", "", ""),
        window("Tabs:PaneTwo", WindowType::User, "", "", ""),
    ];
    let mut ui = GameClientUi::new();
    let mut recorder = Recorder::default();
    let layout_id = ui.load_layout(
        &layout(vec![
            window("Check", WindowType::CheckBox, "", "", ""),
            window("Radio", WindowType::RadioButton, "", "", ""),
            window("Slider", WindowType::HorizontalSlider, "", "", ""),
            window("Progress", WindowType::ProgressBar, "", "", ""),
            window("List", WindowType::ScrollListBox, "", "", ""),
            window("Combo", WindowType::ComboBox, "", "", ""),
            tab,
        ]),
        &mut recorder,
    );

    let roots = ui
        .window_manager()
        .layout_roots(layout_id)
        .unwrap()
        .to_vec();
    let check = roots[0];
    let radio = roots[1];
    let slider = roots[2];
    let progress = roots[3];
    let list = roots[4];
    let combo = roots[5];
    let tabs = roots[6];

    ui.window_manager_mut()
        .gadget_mut(check)
        .unwrap()
        .set_checked(true)
        .expect("check state");
    ui.window_manager_mut()
        .gadget_mut(radio)
        .unwrap()
        .set_radio_selected(true)
        .expect("radio state");
    ui.window_manager_mut()
        .gadget_mut(slider)
        .unwrap()
        .set_slider_position(70)
        .expect("slider position");
    ui.window_manager_mut()
        .gadget_mut(progress)
        .unwrap()
        .set_progress(45)
        .expect("progress percentage");

    {
        let gadget = ui.window_manager_mut().gadget_mut(list).unwrap();
        gadget
            .set_list_box_config(ListBoxConfig {
                visible_rows: 2,
                row_height: 12,
                ..ListBoxConfig::default()
            })
            .expect("list config");
        for item in ["First", "Second", "Third"] {
            gadget.add_list_box_item(item).expect("list item");
        }
        gadget
            .select_list_box_item(Some(1), false)
            .expect("select list row");
        gadget
            .set_list_box_scroll_offset(1)
            .expect("list scroll offset");
    }
    {
        let gadget = ui.window_manager_mut().gadget_mut(combo).unwrap();
        gadget
            .set_combo_box_config(ComboBoxConfig {
                max_display: 2,
                ..ComboBoxConfig::default()
            })
            .expect("combo config");
        gadget.add_combo_box_item("One", 0).expect("combo item");
        gadget.add_combo_box_item("Two", 0).expect("combo item");
        gadget.set_combo_box_open(true).expect("open combo");
    }
    ui.window_manager_mut()
        .set_tab_control_config(
            tabs,
            TabControlConfig {
                tab_count: 2,
                tab_width: 48,
                tab_height: 18,
                ..TabControlConfig::default()
            },
        )
        .expect("tab config");

    let batches = ui
        .build_sprite_batches_with_fonts(
            &MappedImageCollection::default(),
            &FontLibrary::default(),
            &FontConfiguration::default(),
            [800, 600],
        )
        .expect("build retained control visuals");
    let quad_count = batches
        .iter()
        .map(|batch| batch.batch.quad_count())
        .sum::<usize>();
    assert!(
        quad_count >= 17,
        "expected control geometry, got {quad_count} quads"
    );
}
