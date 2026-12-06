//! `WindowTransition` blocks: groups of window transitions that fire on a window.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GUI/GameWindowTransitions.cpp`
//! (`GameWindowTransitionsHandler::m_gameWindowTransitionsFieldParseTable`, `parseWindow`,
//! `INI::parseWindowTransitions`) and `Core/GameEngine/Include/GameClient/GameWindowTransitions.h`.
//!
//! The `Style` row is a `LookupList` upstream (`TransitionStyleNames`). This table keeps the token
//! as written; `game-client` resolves it to its `UiTransitionStyle` when it builds the handler, so
//! `sage-ui` does not depend on the client's transition styles.

use sage_ini::block::{FieldSpec, IniBlockDef, ParseError};
use sage_ini::nested::{DefinitionError, NestedBlock, parse_nested, parse_nested_fields};
use sage_ini::value::{parse_bool, parse_int, parse_text};

/// One `Window` sub-block: a window and the style it animates with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TransitionWindowDefinition {
    /// Window name the transition applies to (`WinName`).
    pub win_name: String,
    /// Transition style token (`Style`), such as `WINFADE` or `FLASH`.
    pub style: String,
    /// Frames to wait before the transition starts (`FrameDelay`).
    pub frame_delay: i32,
}

impl IniBlockDef for TransitionWindowDefinition {
    const BLOCK: &'static str = "Window";

    const FIELDS: &'static [FieldSpec<Self>] = &[
        FieldSpec {
            name: "WinName",
            set: |target, values| {
                target.win_name = parse_text(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "Style",
            set: |target, values| {
                target.style = parse_text(values)?;
                Ok(())
            },
        },
        FieldSpec {
            name: "FrameDelay",
            set: |target, values| {
                target.frame_delay = parse_int(values)?;
                Ok(())
            },
        },
    ];
}

/// One `WindowTransition` group.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WindowTransitionGroup {
    /// Group name written on the block header.
    pub name: String,
    /// Whether the group fires only once (`FireOnce`).
    pub fire_once: bool,
    /// Window transitions in source order.
    pub windows: Vec<TransitionWindowDefinition>,
}

/// Own fields of a `WindowTransition` block; its `Window` sub-blocks are read separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct GroupFields {
    fire_once: bool,
}

impl IniBlockDef for GroupFields {
    const BLOCK: &'static str = "WindowTransition";

    const FIELDS: &'static [FieldSpec<Self>] = &[FieldSpec {
        name: "FireOnce",
        set: |target, values| {
            target.fire_once = parse_bool(values)?;
            Ok(())
        },
    }];
}

/// Parses every `WindowTransition` block of one INI source, in source order.
///
/// # Errors
///
/// Returns [`DefinitionError::Structure`] for malformed nesting and
/// [`DefinitionError::Field`] for an unknown or rejected field.
pub fn parse_window_transitions(
    source: &str,
    file: &str,
) -> Result<Vec<WindowTransitionGroup>, DefinitionError> {
    parse_nested(source)?
        .iter()
        .filter(|block| block.kind == GroupFields::BLOCK)
        .map(|block| group(block, file))
        .collect()
}

fn group(block: &NestedBlock, file: &str) -> Result<WindowTransitionGroup, DefinitionError> {
    let fields: GroupFields = parse_nested_fields(block, file)?;
    let mut windows = Vec::with_capacity(block.children.len());
    for child in &block.children {
        if !child
            .kind
            .eq_ignore_ascii_case(TransitionWindowDefinition::BLOCK)
        {
            return Err(ParseError::UnknownField {
                block: GroupFields::BLOCK.to_owned(),
                field: child.kind.clone(),
                file: file.to_owned(),
                line: child.line,
            }
            .into());
        }
        windows.push(parse_nested_fields(child, file)?);
    }
    Ok(WindowTransitionGroup {
        name: block.name.clone().unwrap_or_default(),
        fire_once: fields.fire_once,
        windows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_reads_fire_once_and_its_window_sub_blocks() {
        let groups = parse_window_transitions(
            "WindowTransition MainMenuFade\n  FireOnce = Yes\n  Window\n    WinName = MainMenu.wnd:ButtonSinglePlayer\n    Style = WINFADE\n    FrameDelay = 2\n  End\nEnd\n",
            "Transitions.ini",
        )
        .unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "MainMenuFade");
        assert!(groups[0].fire_once);
        assert_eq!(
            groups[0].windows[0].win_name,
            "MainMenu.wnd:ButtonSinglePlayer"
        );
        assert_eq!(groups[0].windows[0].style, "WINFADE");
        assert_eq!(groups[0].windows[0].frame_delay, 2);
    }

    #[test]
    fn unknown_sub_block_kinds_are_rejected() {
        let error = parse_window_transitions(
            "WindowTransition G\n  Pane\n  End\nEnd\n",
            "Transitions.ini",
        )
        .unwrap_err();
        assert!(matches!(
            error,
            DefinitionError::Field(ParseError::UnknownField { .. })
        ));
    }
}
