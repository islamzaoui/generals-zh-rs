use super::super::*;
use crate::{
    window_manager::{WindowBounds, WindowPoint},
    window_style::{WindowCallbacks, WindowStatus, WindowStyle, WindowType},
    wnd::{ScreenRect, WindowDefinition},
};

fn combo_box() -> Gadget {
    let definition = WindowDefinition {
        type_name: "COMBOBOX".to_owned(),
        window_type: Some(WindowType::ComboBox),
        name: "Combo".to_owned(),
        status: WindowStatus::ACTIVE | WindowStatus::ENABLED,
        style: WindowStyle::COMBO_BOX,
        rect: ScreenRect {
            x: 10,
            y: 10,
            width: 160,
            height: 24,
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
    };
    Gadget::from_definition(&definition)
}

#[test]
fn combo_box_adds_options_selects_text_and_clears_state() {
    let mut gadget = combo_box();
    assert_eq!(gadget.add_combo_box_item("Alpha", 0xFF00_FFFF), Ok(0));
    assert_eq!(gadget.add_combo_box_item("Beta", 0x00FF_FFFF), Ok(1));
    assert_eq!(gadget.combo_box_selected_index(), None);
    assert_eq!(gadget.combo_box_text(), Some(""));
    assert_eq!(gadget.select_combo_box_item(Some(1)), Ok(true));
    assert_eq!(gadget.combo_box_selected_index(), Some(1));
    assert_eq!(gadget.combo_box_text(), Some("Beta"));
    assert_eq!(gadget.select_combo_box_item(Some(1)), Ok(false));
    assert_eq!(
        gadget.select_combo_box_item(Some(4)),
        Err(GadgetError::InvalidComboBoxIndex(4))
    );
    gadget.clear_combo_box().expect("clear");
    assert_eq!(gadget.combo_box_items(), Some(&[][..]));
    assert_eq!(gadget.combo_box_text(), Some(""));
}

#[test]
fn combo_box_filters_editable_text_and_respects_maximum_length() {
    let mut gadget = combo_box();
    gadget
        .set_combo_box_config(ComboBoxConfig {
            editable: true,
            max_chars: 2,
            max_display: 3,
            filter: EntryFilter::Digits,
        })
        .expect("config");
    assert_eq!(
        gadget.handle_input(GadgetInput::Character('3'), WindowBounds::default()),
        vec![GadgetMessage::ComboTextChanged]
    );
    assert_eq!(
        gadget.handle_input(GadgetInput::Character('x'), WindowBounds::default()),
        Vec::<GadgetMessage>::new()
    );
    assert_eq!(
        gadget.handle_input(GadgetInput::Character('4'), WindowBounds::default()),
        vec![GadgetMessage::ComboTextChanged]
    );
    assert_eq!(
        gadget.handle_input(GadgetInput::Character('5'), WindowBounds::default()),
        Vec::<GadgetMessage>::new()
    );
    assert_eq!(gadget.combo_box_text(), Some("34"));
}

#[test]
fn non_editable_combo_ignores_characters_but_supports_dropdown_and_selection() {
    let mut gadget = combo_box();
    gadget
        .set_combo_box_config(ComboBoxConfig {
            editable: false,
            ..ComboBoxConfig::default()
        })
        .expect("fixed combo config");
    gadget.add_combo_box_item("One", 0).expect("first option");
    gadget.add_combo_box_item("Two", 0).expect("second option");
    assert_eq!(
        gadget.handle_input(GadgetInput::Character('x'), WindowBounds::default()),
        Vec::<GadgetMessage>::new()
    );
    assert_eq!(
        gadget.handle_input(GadgetInput::ToggleDropDown, WindowBounds::default()),
        vec![GadgetMessage::DropDownOpened]
    );
    assert_eq!(
        gadget.handle_input(
            GadgetInput::SelectComboItem { index: 1 },
            WindowBounds::default()
        ),
        vec![
            GadgetMessage::ComboSelectionChanged { index: 1 },
            GadgetMessage::DropDownClosed
        ]
    );
    assert_eq!(gadget.combo_box_text(), Some("Two"));
    assert_eq!(gadget.combo_box_is_open(), Some(false));
}

#[test]
fn combo_box_pointer_and_keyboard_toggle_and_move_options() {
    let mut gadget = combo_box();
    gadget.add_combo_box_item("One", 0).expect("first option");
    gadget.add_combo_box_item("Two", 0).expect("second option");
    let bounds = WindowBounds {
        x: 10,
        y: 10,
        width: 160,
        height: 24,
    };

    assert_eq!(
        gadget.handle_input(
            GadgetInput::LeftButtonUp {
                position: WindowPoint::new(20, 20)
            },
            bounds,
        ),
        vec![GadgetMessage::DropDownOpened]
    );
    assert_eq!(
        gadget.handle_input(
            GadgetInput::Key {
                key: GadgetKey::MoveDown,
                state: GadgetKeyState::Down
            },
            bounds,
        ),
        vec![GadgetMessage::ComboSelectionChanged { index: 0 }]
    );
    assert_eq!(
        gadget.handle_input(
            GadgetInput::Key {
                key: GadgetKey::MoveDown,
                state: GadgetKeyState::Down
            },
            bounds,
        ),
        vec![GadgetMessage::ComboSelectionChanged { index: 1 }]
    );
    assert_eq!(
        gadget.handle_input(
            GadgetInput::Key {
                key: GadgetKey::Activate,
                state: GadgetKeyState::Up
            },
            bounds,
        ),
        vec![GadgetMessage::ComboTextCommitted]
    );
}
