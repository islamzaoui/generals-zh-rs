//! Unit tests for game installation discovery.

use std::fs;
use std::path::{Path, PathBuf};

use super::config::read_config;
use super::scan::has_archive_set;
use super::sources::parse_libraryfolders_vdf;
use super::{AssetDiscoveryOptions, GENERALS_REQUIRED_ARCHIVES, ZERO_HOUR_REQUIRED_ARCHIVES};

fn temp_root(label: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!("sage-vfs-{label}-{}", std::process::id()))
}

#[test]
fn asset_detection_does_not_select_a_parent_of_two_installations() {
    let root = temp_root("steam-root");
    let generals = root.join("Command and Conquer Generals");
    let zero_hour = root.join("Command and Conquer Generals Zero Hour");
    fs::create_dir_all(&generals).unwrap();
    fs::create_dir_all(&zero_hour).unwrap();
    for name in GENERALS_REQUIRED_ARCHIVES {
        fs::write(generals.join(name), b"").unwrap();
    }
    for name in ZERO_HOUR_REQUIRED_ARCHIVES {
        fs::write(zero_hour.join(name), b"").unwrap();
    }

    assert!(!has_archive_set(&root, GENERALS_REQUIRED_ARCHIVES));
    assert!(!has_archive_set(&root, ZERO_HOUR_REQUIRED_ARCHIVES));
    assert!(has_archive_set(&generals, GENERALS_REQUIRED_ARCHIVES));
    assert!(has_archive_set(&zero_hour, ZERO_HOUR_REQUIRED_ARCHIVES));

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn parses_new_and_legacy_steam_libraryfolder_formats() {
    let vdf = r#"
            "libraryfolders"
            {
                "0" { "path" "C:\\Program Files (x86)\\Steam" }
                "1" "D:\\SteamLibrary"
                "2" { "path" "E:\\Games\\Steam" "apps" { "123" "1" } }
            }
        "#;
    let paths = parse_libraryfolders_vdf(vdf);
    assert_eq!(paths.len(), 3);
    assert!(
        paths
            .iter()
            .any(|path| path.to_string_lossy().ends_with("SteamLibrary"))
    );
    assert!(
        paths
            .iter()
            .any(|path| path.to_string_lossy().ends_with("Steam"))
    );
}

#[test]
fn parses_paths_section_from_config_file() {
    let directory = temp_root("config");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("config.toml");
    let source = r#"
            [paths]
            generals_dir = "C:/Games/Generals"
            zero_hour_dir = "D:/Games/Zero Hour"
            mods_dir = "./mods"
            user_maps_dir = "C:/Users/Test/Documents/Maps"
        "#;
    fs::write(&path, source).unwrap();
    let parsed = read_config(&path).unwrap();
    assert_eq!(parsed.generals, Some(PathBuf::from("C:/Games/Generals")));
    assert_eq!(parsed.zero_hour, Some(PathBuf::from("D:/Games/Zero Hour")));
    assert_eq!(parsed.mods, Some(PathBuf::from("./mods")));
    fs::remove_file(path).unwrap();
    fs::remove_dir(directory).unwrap();
}

#[test]
fn supported_command_line_options_preserve_path_values() {
    let options = AssetDiscoveryOptions::from_args([
        "--generals-dir",
        "C:/Games/Generals",
        "--zh-dir",
        "D:/Games/Zero Hour",
        "--mods-dir",
        "./mods",
        "--some-other-option",
    ])
    .unwrap();
    assert_eq!(
        options.generals_dir,
        Some(PathBuf::from("C:/Games/Generals"))
    );
    assert_eq!(
        options.zero_hour_dir,
        Some(PathBuf::from("D:/Games/Zero Hour"))
    );
    assert_eq!(options.mods_dir, Some(PathBuf::from("./mods")));
}
