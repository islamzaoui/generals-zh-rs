//! VFS loader for the upstream `WindowTransitions` group definitions.

use game_client::{
    GameClientUi, UiTransitionGroupDefinition, UiTransitionStyle, UiTransitionWindowDefinition,
};
use game_logic::ini::nested::{NestedBlock, parse_nested};
use sage_ini::IniPreprocessor;
use sage_vfs::VirtualFileSystem;
use tracing::{debug, warn};

/// Loads every mounted `WindowTransitions` INI file and registers its groups.
pub fn load_and_register(vfs: &VirtualFileSystem, ui: &mut GameClientUi) -> usize {
    let files = vfs
        .virtual_paths()
        .filter(|path| {
            path.to_ascii_lowercase().ends_with(".ini")
                && path.split('/').any(|component| {
                    component.eq_ignore_ascii_case("windowtransitions")
                        || component.eq_ignore_ascii_case("windowtransitions.ini")
                })
        })
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let mut registered = 0;
    for path in files {
        let bytes = match vfs.read(&path) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => continue,
            Err(failure) => {
                warn!(path, %failure, "Could not read WindowTransitions INI");
                continue;
            }
        };
        let source = String::from_utf8_lossy(&bytes);
        let expanded =
            match IniPreprocessor::default().preprocess_with_loader(&path, &source, |include| {
                vfs.read(include)
                    .map(|bytes| bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
                    .map_err(|failure| failure.to_string())
            }) {
                Ok(expanded) => expanded,
                Err(failure) => {
                    warn!(path, %failure, "Could not preprocess WindowTransitions INI");
                    continue;
                }
            };
        let roots = match parse_nested(&expanded.source) {
            Ok(roots) => roots,
            Err(failure) => {
                warn!(path, %failure, "Could not parse WindowTransitions INI");
                continue;
            }
        };
        for root in roots {
            if !root.kind.eq_ignore_ascii_case("WindowTransitions") {
                continue;
            }
            let Some(name) = root.name.as_ref() else {
                warn!(
                    path,
                    line = root.line,
                    "Skipping unnamed WindowTransitions group"
                );
                continue;
            };
            match parse_group(name.clone(), &root) {
                Ok(group) => {
                    ui.register_transition_group(group);
                    registered += 1;
                }
                Err(failure) => {
                    warn!(path, group = root.name.as_deref().unwrap_or_default(), %failure, "Skipping invalid WindowTransitions group");
                }
            }
        }
    }
    debug!(groups = registered, "Window transition groups registered");
    registered
}

fn parse_group(name: String, root: &NestedBlock) -> Result<UiTransitionGroupDefinition, String> {
    let fire_once = root
        .entry("FireOnce")
        .and_then(|entry| entry.values.first())
        .is_some_and(|value| {
            value.eq_ignore_ascii_case("yes") || value.eq_ignore_ascii_case("true") || value == "1"
        });
    let mut windows = Vec::new();
    for child in &root.children {
        if !child.kind.eq_ignore_ascii_case("Window") {
            continue;
        }
        let window_name = field(child, "WinName")
            .ok_or_else(|| format!("Window block at line {} has no WinName", child.line))?;
        let style_name =
            field(child, "Style").ok_or_else(|| format!("Window {window_name:?} has no Style"))?;
        let style = UiTransitionStyle::from_name(&style_name).ok_or_else(|| {
            format!("Window {window_name:?} uses unknown transition style {style_name:?}")
        })?;
        let frame_delay = field(child, "FrameDelay").map_or(Ok(0), |value| {
            let delay = value.parse::<i32>().map_err(|failure| {
                format!("Window {window_name:?} has invalid FrameDelay {value:?}: {failure}")
            })?;
            u32::try_from(delay.max(0))
                .map_err(|_| format!("Window {window_name:?} has invalid FrameDelay {value:?}"))
        })?;
        windows.push(UiTransitionWindowDefinition {
            window_name,
            style,
            frame_delay,
        });
    }
    Ok(UiTransitionGroupDefinition {
        name,
        fire_once,
        windows,
    })
}

fn field(block: &NestedBlock, name: &str) -> Option<String> {
    block
        .entry(name)
        .and_then(|entry| entry.values.first())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_transition_filename_component_is_matched_case_insensitively() {
        let path = "data/ini/WindowTransitions.ini";
        assert!(path.split('/').any(|component| {
            component.eq_ignore_ascii_case("windowtransitions")
                || component.eq_ignore_ascii_case("windowtransitions.ini")
        }));
    }

    #[test]
    fn parses_window_transition_groups_with_delay_and_fire_once() {
        let source = r"
WindowTransitions MainMenuOpen
    FireOnce = yes
    Window
        WinName = MainMenu.wnd:MainMenuParent
        Style = WINFADE
        FrameDelay = 2
    End
    Window
        WinName = MainMenu.wnd:MapBorder2
        Style = WINSCALEUP
        FrameDelay = 0
    End
End
";
        let roots = parse_nested(source).expect("nested transition INI");
        assert_eq!(roots.len(), 1);
        let group = parse_group("MainMenuOpen".to_owned(), &roots[0]).expect("transition group");
        assert!(group.fire_once);
        assert_eq!(group.windows.len(), 2);
        assert_eq!(group.windows[0].window_name, "MainMenu.wnd:MainMenuParent");
        assert_eq!(group.windows[0].style, UiTransitionStyle::WindowFade);
        assert_eq!(group.windows[0].frame_delay, 2);
        assert_eq!(group.windows[1].style, UiTransitionStyle::WindowScaleUp);
    }

    #[test]
    fn skips_unknown_transition_style_instead_of_silently_misrendering() {
        let source = r"
WindowTransitions Unsupported
    Window
        WinName = Menu:Panel
        Style = NOT_A_REAL_STYLE
    End
End
";
        let roots = parse_nested(source).expect("nested transition INI");
        assert!(parse_group("Unsupported".to_owned(), &roots[0]).is_err());
    }
}
