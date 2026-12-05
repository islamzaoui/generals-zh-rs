//! Startup localization wiring: the `GameText` table the shell reads labels from.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/GameText.cpp` (`GameTextManager::init`, which
//! loads `data/<language>/Generals.csf` or the debug `data.Generals.str`) and
//! `GeneralsMD/Code/Main/WinMain.cpp` for the file names (`g_strFile`, `g_csfFile`).
//!
//! The launcher loads the table once at startup, the way `TheGameText->init()` runs before the
//! shell exists, and uses it for the window title. The remaining label lookups (menus, dialogs,
//! tooltips) arrive with the `.wnd` window manager in Phase 3.2, which will own this instance.

use sage_ui::GameText;
use sage_vfs::VirtualFileSystem;
use tracing::{info, warn};

/// Language directory used when neither the command line nor `Options.ini` names one.
pub const DEFAULT_LANGUAGE: &str = "English";

/// Label the launcher resolves for its window title.
///
/// Upstream's Win32 layer titles the window with a fixed string, so this key is the port's own;
/// when a table does not define it the built-in title is kept.
pub const TITLE_LABEL: &str = "GUI:GameTitle";

/// Loads the game's string table from the mounted assets.
#[must_use]
pub fn load_game_text(vfs: &VirtualFileSystem, language: &str) -> GameText {
    let mut text = GameText::new();
    match text.load_from_vfs(vfs, language) {
        Ok(loaded) => info!(
            source = %loaded.source,
            labels = loaded.entries,
            format = ?loaded.kind,
            language = text.language(),
            "Game text loaded"
        ),
        Err(failure) => {
            warn!(%failure, "No localized string table is mounted; labels will be missing");
        }
    }
    let shell_labels = text.labels_with_prefix("GUI:").len();
    info!(
        shell_labels,
        map_labels = text.map_len(),
        "Localized label index ready"
    );
    text
}

/// Resolves the window title, keeping `fallback` when the table has no title label.
#[must_use]
pub fn window_title(text: &GameText, fallback: &str) -> String {
    match text.lookup(TITLE_LABEL) {
        Some(title) => title.to_owned(),
        None => fallback.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    static NEXT: AtomicU32 = AtomicU32::new(0);

    struct TempAssets(PathBuf);

    impl Drop for TempAssets {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn assets(files: &[(&str, &str)]) -> (TempAssets, VirtualFileSystem) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/launcher-text-tests")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir_all(&root).expect("asset root");
        for (relative, contents) in files {
            let path = root.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("asset directory");
            }
            fs::write(&path, contents).expect("asset file");
        }
        let mut vfs = VirtualFileSystem::default();
        vfs.mount_directory(&root).expect("mount assets");
        (TempAssets(root), vfs)
    }

    const TEXT_TABLE: &str = "\
GUI:GameTitle
\"Command & Conquer Generals - Zero Hour (Rust Port)\"
END

GUI:MainMenu
\"Main Menu\"
END
";

    #[test]
    fn loads_the_text_table_and_resolves_labels() {
        let (_assets, vfs) = assets(&[("Data/Generals.str", TEXT_TABLE)]);
        let text = load_game_text(&vfs, DEFAULT_LANGUAGE);
        assert_eq!(text.len(), 2);
        assert_eq!(text.lookup("GUI:MainMenu"), Some("Main Menu"));
        assert_eq!(
            window_title(&text, "fallback"),
            "Command & Conquer Generals - Zero Hour (Rust Port)"
        );
        assert!(text.labels_with_prefix("GUI:").contains(&"GUI:MainMenu"));
    }

    #[test]
    fn keeps_the_fallback_title_without_a_table() {
        let (_assets, vfs) = assets(&[]);
        let text = load_game_text(&vfs, DEFAULT_LANGUAGE);
        assert!(text.is_empty());
        assert_eq!(window_title(&text, "Generals"), "Generals");
    }
}
