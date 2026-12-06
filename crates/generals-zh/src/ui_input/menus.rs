//! Main Menu WND loading, dropdown routing, and destination layout stack.

use game_client::GameClientUi;
use sage_ui::{GameText, WindowLayoutId, WindowStatus, WindowStyle};
use sage_vfs::VirtualFileSystem;
use winit::dpi::PhysicalSize;

use super::{MainMenuCommand, UiShellCallbacks};

/// Parses and loads the installed Main Menu layout, including localization and tab order.
pub fn load_main_menu_layout(
    vfs: &VirtualFileSystem,
    ui: &mut GameClientUi,
    callbacks: &mut UiShellCallbacks,
    size: PhysicalSize<u32>,
    game_text: &GameText,
) {
    if !ui.window_manager().roots().is_empty() {
        return;
    }
    let Some(path) = vfs
        .virtual_paths()
        .find(|path| path.to_ascii_lowercase().ends_with("mainmenu.wnd"))
    else {
        tracing::warn!("No MainMenu.wnd was found in the mounted game assets");
        return;
    };
    let Some(layout) = load_layout_from_vfs(path, vfs, ui, callbacks, size, game_text) else {
        return;
    };
    let transition_groups = crate::ui_transitions::load_and_register(vfs, ui);
    tracing::info!(
        transition_groups,
        "Registered WindowTransitions for the Main Menu"
    );
    transition_set(ui, "MainMenuDefaultMenuLogoFade", true);
    transition_set(ui, "MainMenuDefaultMenu", false);
    callbacks.main_menu_root = ui
        .window_manager()
        .layout_roots(layout)
        .and_then(|roots| roots.first().copied());
    for suffix in ["MapBorder", "MapBorder1", "MapBorder3", "MapBorder4"] {
        set_menu_dropdown(ui, suffix, false);
    }
    set_menu_dropdown(ui, "MapBorder2", true);
    refresh_tab_order(ui, callbacks);
    tracing::info!(
        path,
        layout = layout.get(),
        windows = ui.window_manager().draw_order().len(),
        "Loaded MainMenu.wnd into the retained UI runtime"
    );
}

/// Applies queued Main Menu dropdown changes after input dispatch has completed.
#[allow(clippy::too_many_lines)]
pub fn apply_main_menu_commands(
    ui: &mut GameClientUi,
    callbacks: &mut UiShellCallbacks,
    vfs: &VirtualFileSystem,
    size: PhysicalSize<u32>,
    game_text: &GameText,
) {
    for command in callbacks.take_commands() {
        match command {
            MainMenuCommand::ShowMain => {
                if !menu_is_hidden(ui, "MapBorder") {
                    transition_remove(ui, "MainMenuSinglePlayerMenu");
                    transition_reverse(ui, "MainMenuSinglePlayerMenuBack");
                } else if !menu_is_hidden(ui, "MapBorder1") {
                    transition_remove(ui, "MainMenuMultiPlayerMenu");
                    transition_reverse(ui, "MainMenuMultiPlayerMenuReverse");
                } else if !menu_is_hidden(ui, "MapBorder3") {
                    transition_remove(ui, "MainMenuLoadReplayMenu");
                    transition_reverse(ui, "MainMenuLoadReplayMenuBack");
                }
                transition_set(ui, "MainMenuDefaultMenu", false);
                while let Some(layout) = callbacks.pushed_layouts.pop() {
                    if let Err(failure) = ui.destroy_layout(layout, callbacks) {
                        tracing::warn!(%failure, "Could not close the active destination WND layout");
                    }
                }
                if let Some(root) = callbacks.main_menu_root {
                    if let Err(failure) = ui.window_manager_mut().set_hidden(root, false) {
                        tracing::warn!(%failure, "Could not restore the Main Menu");
                    }
                }
                set_menu_dropdown(ui, "MapBorder", false);
                set_menu_dropdown(ui, "MapBorder1", false);
                set_menu_dropdown(ui, "MapBorder3", false);
                set_menu_dropdown(ui, "MapBorder4", false);
                set_menu_dropdown(ui, "MapBorder2", true);
                refresh_tab_order(ui, callbacks);
            }
            MainMenuCommand::ShowSinglePlayer => {
                transition_remove(ui, "MainMenuDefaultMenu");
                transition_reverse(ui, "MainMenuDefaultMenuBack");
                transition_set(ui, "MainMenuSinglePlayerMenu", false);
                set_menu_dropdown(ui, "MapBorder2", false);
                set_menu_dropdown(ui, "MapBorder1", false);
                set_menu_dropdown(ui, "MapBorder", true);
            }
            MainMenuCommand::ShowMultiplayer => {
                transition_remove(ui, "MainMenuDefaultMenu");
                transition_reverse(ui, "MainMenuDefaultMenuBack");
                transition_set(ui, "MainMenuMultiPlayerMenu", false);
                set_menu_dropdown(ui, "MapBorder2", false);
                set_menu_dropdown(ui, "MapBorder", false);
                set_menu_dropdown(ui, "MapBorder1", true);
            }
            MainMenuCommand::ShowReplay => {
                transition_remove(ui, "MainMenuDefaultMenu");
                transition_reverse(ui, "MainMenuDefaultMenuBack");
                transition_set(ui, "MainMenuLoadReplayMenu", false);
                set_menu_dropdown(ui, "MapBorder2", false);
                set_menu_dropdown(ui, "MapBorder3", true);
            }
            MainMenuCommand::SelectOnline => {
                transition_reverse(ui, "MainMenuMultiPlayerMenuTransitionToNext");
                tracing::info!("Online selected; the Steam-backed screens are scoped to Phase 6");
            }
            MainMenuCommand::SelectNetwork => {
                transition_reverse(ui, "MainMenuMultiPlayerMenuTransitionToNext");
                push_destination_layout(
                    "Menus/LanLobbyMenu.wnd",
                    vfs,
                    ui,
                    callbacks,
                    size,
                    game_text,
                );
            }
            MainMenuCommand::SelectSkirmish => {
                transition_remove(ui, "MainMenuFactionSkirmish");
                transition_reverse(ui, "MainMenuSinglePlayerMenuBackSkirmish");
                push_destination_layout(
                    "Menus/SkirmishGameOptionsMenu.wnd",
                    vfs,
                    ui,
                    callbacks,
                    size,
                    game_text,
                );
            }
            MainMenuCommand::SelectReplay => {
                transition_reverse(ui, "MainMenuLoadReplayMenuBackTransition");
                push_destination_layout(
                    "Menus/ReplayMenu.wnd",
                    vfs,
                    ui,
                    callbacks,
                    size,
                    game_text,
                );
            }
            MainMenuCommand::SelectLoadGame => {
                transition_reverse(ui, "MainMenuLoadReplayMenuBackTransition");
                push_destination_layout("Menus/SaveLoad.wnd", vfs, ui, callbacks, size, game_text);
            }
            MainMenuCommand::SelectCredits => {
                transition_reverse(ui, "MainMenuDefaultMenu");
                push_destination_layout(
                    "Menus/CreditsMenu.wnd",
                    vfs,
                    ui,
                    callbacks,
                    size,
                    game_text,
                );
            }
            MainMenuCommand::OpenOptions => push_destination_layout(
                "Menus/OptionsMenu.wnd",
                vfs,
                ui,
                callbacks,
                size,
                game_text,
            ),
            MainMenuCommand::HoverTraining => {
                transition_set(ui, "MainMenuFactionTraining", false);
            }
            MainMenuCommand::LeaveTraining => {
                transition_reverse(ui, "MainMenuFactionTraining");
            }
            MainMenuCommand::HoverSkirmish => {
                transition_set(ui, "MainMenuFactionSkirmish", false);
            }
            MainMenuCommand::LeaveSkirmish => {
                transition_reverse(ui, "MainMenuFactionSkirmish");
            }
            MainMenuCommand::HoverUsa => {
                transition_set(ui, "MainMenuFactionUS", false);
            }
            MainMenuCommand::LeaveUsa => {
                transition_reverse(ui, "MainMenuFactionUS");
            }
            MainMenuCommand::HoverGla => {
                transition_set(ui, "MainMenuFactionGLA", false);
            }
            MainMenuCommand::LeaveGla => {
                transition_reverse(ui, "MainMenuFactionGLA");
            }
            MainMenuCommand::HoverChina => {
                transition_set(ui, "MainMenuFactionChina", false);
            }
            MainMenuCommand::LeaveChina => {
                transition_reverse(ui, "MainMenuFactionChina");
            }
            MainMenuCommand::Quit => {
                tracing::info!("Main Menu Exit selected");
            }
        }
    }
}

fn menu_is_hidden(ui: &GameClientUi, suffix: &str) -> bool {
    let name = format!("MainMenu.wnd:{suffix}");
    ui.window_manager()
        .find_window(&name)
        .is_none_or(|id| ui.window_manager().is_hidden(id))
}

fn transition_set(ui: &mut GameClientUi, name: &str, immediate: bool) {
    if ui.has_transition_group(name) {
        ui.set_transition_group(name, immediate);
    }
}

fn transition_reverse(ui: &mut GameClientUi, name: &str) {
    if ui.has_transition_group(name) {
        ui.reverse_transition_group(name);
    }
}

fn transition_remove(ui: &mut GameClientUi, name: &str) {
    if ui.has_transition_group(name) {
        ui.remove_transition_group(name, false);
    }
}

fn push_destination_layout(
    path: &str,
    vfs: &VirtualFileSystem,
    ui: &mut GameClientUi,
    callbacks: &mut UiShellCallbacks,
    size: PhysicalSize<u32>,
    game_text: &GameText,
) {
    if let Some(layout) = load_layout_from_vfs(path, vfs, ui, callbacks, size, game_text) {
        callbacks.pushed_layouts.push(layout);
        if let Some(root) = callbacks.main_menu_root {
            if let Err(failure) = ui.window_manager_mut().set_hidden(root, true) {
                tracing::warn!(%failure, "Could not hide the Main Menu behind a destination layout");
            }
        }
        refresh_tab_order(ui, callbacks);
        tracing::info!(path, "Opened destination WND layout");
    } else {
        tracing::warn!(
            path,
            "Destination WND layout is absent or invalid in the mounted assets"
        );
    }
}

fn load_layout_from_vfs(
    path: &str,
    vfs: &VirtualFileSystem,
    ui: &mut GameClientUi,
    callbacks: &mut UiShellCallbacks,
    size: PhysicalSize<u32>,
    game_text: &GameText,
) -> Option<WindowLayoutId> {
    let bytes = match vfs.read(path) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return None,
        Err(failure) => {
            tracing::warn!(path, %failure, "Could not read destination WND layout");
            return None;
        }
    };
    let source = String::from_utf8_lossy(&bytes);
    let width = i32::try_from(size.width).unwrap_or(i32::MAX).max(1);
    let height = i32::try_from(size.height).unwrap_or(i32::MAX).max(1);
    let mut script = match sage_ui::parse_layout(&source, width, height) {
        Ok(script) => script,
        Err(failure) => {
            tracing::warn!(path, %failure, "Could not parse destination WND layout");
            return None;
        }
    };
    resolve_window_labels(&mut script.windows, game_text);
    let layout = ui.load_layout(&script, callbacks);
    let mut tab_order = Vec::new();
    for id in ui.window_manager().draw_order() {
        let Some(window) = ui.window_manager().window(id) else {
            continue;
        };
        if window.layout() != layout {
            continue;
        }
        callbacks.bind_window(id, window.definition().name.clone());
        if !ui.window_manager().is_hidden(id)
            && (window.status().contains(WindowStatus::TABSTOP)
                || window.definition().style.contains(WindowStyle::TABSTOP))
        {
            tab_order.push(id);
        }
    }
    if let Err(failure) = ui.register_tab_order(&tab_order) {
        tracing::warn!(%failure, "Could not register destination keyboard traversal order");
    } else if let Some(first) = tab_order.first() {
        if let Err(failure) = ui.set_focus(Some(*first), callbacks) {
            tracing::warn!(%failure, "Could not focus the destination layout");
        }
    }
    tracing::info!(
        path,
        windows = tab_order.len(),
        "Loaded destination WND layout"
    );
    Some(layout)
}

fn resolve_window_labels(windows: &mut [sage_ui::WindowDefinition], game_text: &GameText) {
    for window in windows {
        if let Some(text) = game_text.lookup(&window.text_label) {
            window.text_label = text.to_owned();
        }
        if let Some(text) = game_text.lookup(&window.tooltip_label) {
            window.tooltip_label = text.to_owned();
        }
        resolve_window_labels(&mut window.children, game_text);
    }
}

fn refresh_tab_order(ui: &mut GameClientUi, callbacks: &mut UiShellCallbacks) {
    let tab_order = ui
        .window_manager()
        .draw_order()
        .into_iter()
        .filter(|id| {
            !ui.window_manager().is_hidden(*id)
                && ui.window_manager().window(*id).is_some_and(|window| {
                    window.status().contains(WindowStatus::TABSTOP)
                        || window.definition().style.contains(WindowStyle::TABSTOP)
                })
        })
        .collect::<Vec<_>>();
    if let Err(failure) = ui.register_tab_order(&tab_order) {
        tracing::warn!(%failure, "Could not restore menu keyboard traversal order");
    } else if let Some(first) = tab_order.first() {
        if let Err(failure) = ui.set_focus(Some(*first), callbacks) {
            tracing::warn!(%failure, "Could not restore menu keyboard focus");
        }
    }
}

fn set_menu_dropdown(ui: &mut GameClientUi, suffix: &str, visible: bool) {
    let name = format!("MainMenu.wnd:{suffix}");
    let Some(id) = ui.window_manager().find_window(&name) else {
        tracing::debug!(name, "Main Menu dropdown is absent from this WND asset");
        return;
    };
    if let Err(failure) = ui.window_manager_mut().set_hidden(id, !visible) {
        tracing::warn!(name, %failure, "Could not change Main Menu dropdown visibility");
    }
}
