use super::super::*;
use crate::{
    window_manager::{WindowBounds, WindowPoint},
    window_style::ColorRgba,
    window_style::{WindowCallbacks, WindowStatus, WindowStyle, WindowType},
    wnd::{ScreenRect, WindowDefinition},
};

fn list_box() -> Gadget {
    let definition = WindowDefinition {
        type_name: "SCROLLLISTBOX".to_owned(),
        window_type: Some(WindowType::ScrollListBox),
        name: "List".to_owned(),
        status: WindowStatus::ACTIVE | WindowStatus::ENABLED,
        style: WindowStyle::SCROLL_LIST_BOX,
        rect: ScreenRect {
            x: 10,
            y: 10,
            width: 100,
            height: 40,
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

fn config(max_entries: usize, visible_rows: usize) -> ListBoxConfig {
    ListBoxConfig {
        max_entries,
        visible_rows,
        row_height: 10,
        auto_scroll: false,
        auto_purge: false,
        multi_select: false,
        force_select: false,
    }
}

#[test]
fn list_box_add_remove_clear_and_capacity_are_checked() {
    let mut gadget = list_box();
    gadget.set_list_box_config(config(2, 2)).expect("config");
    assert_eq!(gadget.add_list_box_item("one"), Ok(0));
    assert_eq!(gadget.add_list_box_item("two"), Ok(1));
    assert_eq!(
        gadget.add_list_box_item("three"),
        Err(GadgetError::ListBoxFull)
    );
    assert_eq!(gadget.remove_list_box_item(0), Ok("one".to_owned()));
    assert_eq!(gadget.list_box_items(), Some(&["two".to_owned()][..]));
    assert_eq!(
        gadget.remove_list_box_item(8),
        Err(GadgetError::InvalidListBoxIndex(8))
    );
    gadget.clear_list_box().expect("clear");
    assert_eq!(gadget.list_box_items(), Some(&[][..]));
}

#[test]
fn list_box_auto_purge_preserves_selection_and_scroll_indices() {
    let mut gadget = list_box();
    gadget
        .set_list_box_config(ListBoxConfig {
            max_entries: 2,
            visible_rows: 1,
            row_height: 10,
            auto_scroll: true,
            auto_purge: true,
            multi_select: false,
            force_select: false,
        })
        .expect("purge config");
    gadget.add_list_box_item("one").expect("one");
    gadget.add_list_box_item("two").expect("two");
    assert_eq!(gadget.list_box_scroll_offset(), Some(1));
    gadget
        .select_list_box_item(Some(1), false)
        .expect("select second");
    gadget.add_list_box_item("three").expect("three");
    assert_eq!(
        gadget.list_box_items(),
        Some(&["two".to_owned(), "three".to_owned()][..])
    );
    assert_eq!(gadget.list_box_selection(), Some(vec![0]));
    assert_eq!(gadget.list_box_scroll_offset(), Some(1));
}

#[test]
fn list_box_multi_selection_and_force_select_are_enforced() {
    let mut gadget = list_box();
    gadget
        .set_list_box_config(ListBoxConfig {
            max_entries: 4,
            visible_rows: 4,
            row_height: 10,
            auto_scroll: false,
            auto_purge: false,
            multi_select: true,
            force_select: true,
        })
        .expect("multi-select config");
    for item in ["one", "two", "three"] {
        gadget.add_list_box_item(item).expect("append");
    }
    gadget
        .select_list_box_item(Some(0), false)
        .expect("select zero");
    gadget
        .select_list_box_item(Some(1), true)
        .expect("select one");
    assert_eq!(gadget.list_box_selection(), Some(vec![0, 1]));
    gadget
        .select_list_box_item(Some(1), true)
        .expect("toggle one");
    assert_eq!(gadget.list_box_selection(), Some(vec![0]));
    gadget
        .select_list_box_item(None, false)
        .expect("force selected");
    assert_eq!(gadget.list_box_selection(), Some(vec![0]));
}

#[test]
fn list_box_pointer_selection_and_keyboard_navigation_emit_messages() {
    let mut gadget = list_box();
    gadget.set_list_box_config(config(10, 4)).expect("config");
    for item in ["zero", "one", "two"] {
        gadget.add_list_box_item(item).expect("append");
    }
    let bounds = WindowBounds {
        x: 10,
        y: 10,
        width: 100,
        height: 40,
    };
    assert_eq!(
        gadget.handle_input(
            GadgetInput::LeftButtonUp {
                position: WindowPoint::new(20, 22),
            },
            bounds,
        ),
        vec![GadgetMessage::ListSelectionChanged]
    );
    assert_eq!(gadget.list_box_selected_index(), Some(1));
    assert_eq!(
        gadget.handle_input(
            GadgetInput::Key {
                key: GadgetKey::MoveDown,
                state: GadgetKeyState::Down,
            },
            bounds,
        ),
        vec![GadgetMessage::ListSelectionChanged]
    );
    assert_eq!(gadget.list_box_selected_index(), Some(2));
    assert_eq!(
        gadget.handle_input(
            GadgetInput::Key {
                key: GadgetKey::Activate,
                state: GadgetKeyState::Up,
            },
            bounds,
        ),
        vec![GadgetMessage::ListDoubleClicked { index: 2 }]
    );
}

#[test]
fn list_box_mouse_wheel_scrolls_and_clamps_to_the_visible_range() {
    let mut gadget = list_box();
    gadget.set_list_box_config(config(10, 2)).expect("config");
    for item in ["zero", "one", "two", "three", "four"] {
        gadget.add_list_box_item(item).expect("append");
    }
    let bounds = WindowBounds::default();

    assert_eq!(
        gadget.handle_input(GadgetInput::MouseWheel { delta: -1 }, bounds),
        vec![GadgetMessage::ListScrolled { offset: 1 }]
    );
    assert_eq!(gadget.list_box_scroll_offset(), Some(1));
    assert_eq!(
        gadget.handle_input(GadgetInput::MouseWheel { delta: -20 }, bounds),
        vec![GadgetMessage::ListScrolled { offset: 3 }]
    );
    assert_eq!(gadget.list_box_scroll_offset(), Some(3));
    assert_eq!(
        gadget.handle_input(GadgetInput::MouseWheel { delta: 1 }, bounds),
        vec![GadgetMessage::ListScrolled { offset: 2 }]
    );
    assert_eq!(
        gadget.handle_input(GadgetInput::MouseWheel { delta: 20 }, bounds),
        vec![GadgetMessage::ListScrolled { offset: 0 }]
    );
    assert_eq!(
        gadget.handle_input(GadgetInput::MouseWheel { delta: 1 }, bounds),
        Vec::<GadgetMessage>::new()
    );
}

#[test]
fn list_box_rejects_invalid_geometry_and_selection_indices() {
    let mut gadget = list_box();
    assert_eq!(
        gadget.set_list_box_config(ListBoxConfig {
            row_height: 0,
            ..ListBoxConfig::default()
        }),
        Err(GadgetError::InvalidListBoxConfig)
    );
    gadget.add_list_box_item("one").expect("append");
    assert_eq!(
        gadget.select_list_box_item(Some(4), false),
        Err(GadgetError::InvalidListBoxIndex(4))
    );
}

#[test]
fn list_box_supports_percentage_columns_colored_cells_and_row_reindexing() {
    let mut gadget = list_box();
    gadget
        .set_list_box_column_widths(&[35, 65])
        .expect("two columns");
    gadget.add_list_box_item("player one").expect("first row");
    gadget.add_list_box_item("player two").expect("second row");
    gadget
        .set_list_box_cell_text(0, 1, "USA", Some(ColorRgba::new(120, 200, 255, 255)))
        .expect("write second column");
    assert_eq!(gadget.list_box_column_widths(), Some(&[35, 65][..]));
    assert_eq!(gadget.list_box_cell(0, 0).unwrap().text, "player one");
    assert_eq!(gadget.list_box_cell(0, 1).unwrap().text, "USA");
    assert_eq!(
        gadget.list_box_cell(0, 1).unwrap().color,
        Some(ColorRgba::new(120, 200, 255, 255))
    );
    assert_eq!(
        gadget.set_list_box_cell_text(0, 2, "invalid", None),
        Err(GadgetError::InvalidListBoxColumn(2))
    );
    assert_eq!(
        gadget.set_list_box_column_widths(&[60, 30]),
        Err(GadgetError::InvalidListBoxConfig)
    );
    gadget.remove_list_box_item(0).expect("remove first row");
    assert_eq!(gadget.list_box_cell(0, 0).unwrap().text, "player two");
    gadget.clear_list_box().expect("clear cells");
    assert_eq!(gadget.list_box_cell(0, 0), None);
}
