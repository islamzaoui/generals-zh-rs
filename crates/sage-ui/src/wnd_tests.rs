//! Regression tests for the `.wnd` layout parser.

use crate::window_style::{WindowColor, WindowStatus, WindowStyle, WindowType};
use crate::wnd::{WndError, parse_layout};

const NESTED_LAYOUT: &str = r#"
FILE_VERSION = 2;
ENABLEDCOLOR = 10 20 30;
FONT = NAME: "Arial", SIZE: 14, BOLD: 1;
WINDOW
    WINDOWTYPE = USER;
    SCREENRECT = UPPERLEFT: 10 20, BOTTOMRIGHT: 110 120, CREATIONRESOLUTION: 800 600;
    NAME = "Root";
    STATUS = ACTIVE+ENABLED;
    CHILD
        ENABLEDCOLOR = 40 50 60;
        WINDOW
            WINDOWTYPE = PUSHBUTTON;
            SCREENRECT = UPPERLEFT: 20 30, BOTTOMRIGHT: 60 70, CREATIONRESOLUTION: 800 600;
            NAME = "Root:First";
            CHILD
                WINDOW
                    WINDOWTYPE = STATICTEXT;
                    SCREENRECT = UPPERLEFT: 25 35, BOTTOMRIGHT: 30 40, CREATIONRESOLUTION: 800 600;
                    NAME = "Root:First:Label";
                END
            ENDALLCHILDREN
        END
        WINDOW
            WINDOWTYPE = CHECKBOX;
            SCREENRECT = UPPERLEFT: 70 80, BOTTOMRIGHT: 90 100, CREATIONRESOLUTION: 800 600;
            NAME = "Root:Second";
        END
    ENDALLCHILDREN
END
"#;

#[test]
fn version_two_without_layout_block_keeps_first_window() {
    let layout = parse_layout(NESTED_LAYOUT, 800, 600).expect("valid layout");
    assert_eq!(layout.version, 2);
    assert_eq!(layout.windows.len(), 1);
    assert_eq!(layout.windows[0].window_type, Some(WindowType::User));
    assert!(layout.windows[0].style.contains(WindowStyle::USER));
    assert!(layout.windows[0].status.contains(WindowStatus::ACTIVE));
    assert_eq!(layout.defaults.enabled_color, WindowColor::Rgb(40, 50, 60));
    assert_eq!(
        layout.windows[0].font.as_ref().map(|font| font.name.as_str()),
        Some("Arial")
    );
}

#[test]
fn nested_child_blocks_preserve_grandchildren_and_later_siblings() {
    let layout = parse_layout(NESTED_LAYOUT, 1600, 1200).expect("valid layout");
    let root = &layout.windows[0];
    assert_eq!((root.rect.x, root.rect.y, root.rect.width, root.rect.height), (20, 40, 200, 200));
    assert_eq!(root.children.len(), 2);

    let first = &root.children[0];
    assert_eq!(first.window_type, Some(WindowType::PushButton));
    assert_eq!((first.rect.x, first.rect.y), (20, 20));
    assert_eq!(first.children.len(), 1);

    let grandchild = &first.children[0];
    assert_eq!(grandchild.window_type, Some(WindowType::StaticText));
    assert_eq!((grandchild.rect.x, grandchild.rect.y), (10, 10));
    assert_eq!((grandchild.rect.width, grandchild.rect.height), (10, 10));

    let second = &root.children[1];
    assert_eq!(second.window_type, Some(WindowType::CheckBox));
    assert_eq!((second.rect.x, second.rect.y), (120, 120));
}

#[test]
fn version_two_layout_callbacks_are_parsed() {
    let source = r#"
FILE_VERSION = 2;
STARTLAYOUTBLOCK
    LAYOUTINIT = "init_layout";
    LAYOUTUPDATE = "update_layout";
    LAYOUTSHUTDOWN = "shutdown_layout";
ENDLAYOUTBLOCK
WINDOW
    WINDOWTYPE = USER;
    SCREENRECT = UPPERLEFT: 0 0, BOTTOMRIGHT: 100 100, CREATIONRESOLUTION: 800 600;
END
"#;
    let layout = parse_layout(source, 800, 600).expect("valid layout");
    assert_eq!(layout.init, "init_layout");
    assert_eq!(layout.update, "update_layout");
    assert_eq!(layout.shutdown, "shutdown_layout");
    assert_eq!(layout.windows.len(), 1);
}

#[test]
fn duplicate_names_are_rejected_across_nested_windows() {
    let source = r#"
FILE_VERSION = 1;
WINDOW
    WINDOWTYPE = USER;
    SCREENRECT = UPPERLEFT: 0 0, BOTTOMRIGHT: 100 100, CREATIONRESOLUTION: 800 600;
    NAME = "Same";
    CHILD
        WINDOW
            WINDOWTYPE = USER;
            SCREENRECT = UPPERLEFT: 0 0, BOTTOMRIGHT: 10 10, CREATIONRESOLUTION: 800 600;
            NAME = "Same";
        END
    ENDALLCHILDREN
END
"#;
    assert_eq!(
        parse_layout(source, 800, 600).unwrap_err(),
        WndError::DuplicateName("Same".to_owned())
    );
}

#[test]
fn rejects_non_positive_creation_resolution() {
    let source = r#"
FILE_VERSION = 1;
WINDOW
    WINDOWTYPE = USER;
    SCREENRECT = UPPERLEFT: 0 0, BOTTOMRIGHT: 10 10, CREATIONRESOLUTION: 0 600;
END
"#;
    assert!(matches!(
        parse_layout(source, 800, 600),
        Err(WndError::InvalidScreenRect(_))
    ));
}
