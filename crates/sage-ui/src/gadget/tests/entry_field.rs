use super::super::*;
use crate::{
    window_manager::WindowBounds,
    window_style::{WindowCallbacks, WindowStatus, WindowStyle, WindowType},
    wnd::{ScreenRect, WindowDefinition},
};

fn entry_field() -> Gadget {
    entry_field_with_label("")
}

fn entry_field_with_label(label: &str) -> Gadget {
    let definition = WindowDefinition {
        type_name: "ENTRYFIELD".to_owned(),
        window_type: Some(WindowType::EntryField),
        name: "Entry".to_owned(),
        status: WindowStatus::ACTIVE | WindowStatus::ENABLED,
        style: WindowStyle::ENTRY_FIELD,
        rect: ScreenRect {
            x: 0,
            y: 0,
            width: 200,
            height: 24,
            creation_width: 800,
            creation_height: 600,
        },
        text_label: label.to_owned(),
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
fn entry_field_applies_filter_limit_and_secret_display() {
    let mut gadget = entry_field();
    gadget
        .set_entry_field_config(EntryFieldConfig {
            max_chars: 4,
            secret: true,
            filter: EntryFilter::Digits,
        })
        .expect("entry config");

    let mut accepted = 0;
    for character in ['1', 'x', '2', '3', '4', '5'] {
        let messages =
            gadget.handle_input(GadgetInput::Character(character), WindowBounds::default());
        if character.is_ascii_digit() && accepted < 4 {
            accepted += 1;
            assert_eq!(messages, vec![GadgetMessage::TextChanged]);
        } else {
            assert_eq!(messages, Vec::<GadgetMessage>::new());
        }
    }
    assert_eq!(gadget.entry_text(), Some("1234"));
    assert_eq!(gadget.entry_display_text().as_deref(), Some("****"));
}

#[test]
fn entry_field_backspace_and_commit_emit_distinct_messages() {
    let mut gadget = entry_field();
    gadget.set_entry_text("AB").expect("initial text");
    assert_eq!(
        gadget.handle_input(
            GadgetInput::Key {
                key: GadgetKey::Backspace,
                state: GadgetKeyState::Down,
            },
            WindowBounds::default(),
        ),
        vec![GadgetMessage::TextChanged]
    );
    assert_eq!(gadget.entry_text(), Some("A"));
    assert_eq!(
        gadget.handle_input(GadgetInput::CommitText, WindowBounds::default()),
        vec![GadgetMessage::TextCommitted]
    );
}

#[test]
fn entry_field_supports_unicode_alphanumeric_and_ascii_only_filters() {
    let mut gadget = entry_field();
    gadget
        .set_entry_field_config(EntryFieldConfig {
            max_chars: 10,
            secret: false,
            filter: EntryFilter::AlphaNumeric,
        })
        .expect("alphanumeric config");
    assert_eq!(
        gadget.handle_input(GadgetInput::Character('é'), WindowBounds::default()),
        vec![GadgetMessage::TextChanged]
    );
    gadget
        .set_entry_field_config(EntryFieldConfig {
            max_chars: 10,
            secret: false,
            filter: EntryFilter::Ascii,
        })
        .expect("ASCII config");
    assert_eq!(
        gadget.handle_input(GadgetInput::Character('é'), WindowBounds::default()),
        Vec::<GadgetMessage>::new()
    );
    assert_eq!(
        gadget.handle_input(GadgetInput::Character('Z'), WindowBounds::default()),
        vec![GadgetMessage::TextChanged]
    );
    assert_eq!(gadget.entry_text(), Some("éZ"));
}

#[test]
fn entry_field_initial_text_comes_from_wnd_label_and_limits_only_typed_input() {
    let mut gadget = entry_field_with_label("Initial label");
    assert_eq!(gadget.entry_text(), Some("Initial label"));
    gadget
        .set_entry_field_config(EntryFieldConfig {
            max_chars: 1,
            secret: false,
            filter: EntryFilter::Any,
        })
        .expect("short config");
    gadget
        .set_entry_text("existing text")
        .expect("programmatic text");
    assert_eq!(gadget.entry_text(), Some("existing text"));
    assert_eq!(
        gadget.handle_input(GadgetInput::Character('!'), WindowBounds::default()),
        Vec::<GadgetMessage>::new()
    );
}

#[test]
fn entry_field_methods_reject_other_gadget_types() {
    let definition = WindowDefinition {
        type_name: "STATICTEXT".to_owned(),
        window_type: Some(WindowType::StaticText),
        name: "Static".to_owned(),
        status: WindowStatus::ACTIVE | WindowStatus::ENABLED,
        style: WindowStyle::STATIC_TEXT,
        rect: ScreenRect {
            x: 0,
            y: 0,
            width: 100,
            height: 20,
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
    let mut gadget = Gadget::from_definition(&definition);
    assert_eq!(
        gadget.set_entry_text("wrong type"),
        Err(GadgetError::WrongType)
    );
}
