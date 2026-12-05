//! Unit tests for the virtual file system, path normalization, and asset validation.

use std::fs;
use std::path::{Path, PathBuf};

use crate::archives::sorted_big_archives;
use crate::locations::validate_required_archives;
use crate::{AssetLocations, VfsError, VirtualFileSystem, normalize_vfs_path};

fn temp_dir(label: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join(format!("sage-vfs-{label}-{}", std::process::id()))
}

#[test]
fn loose_mounts_are_case_insensitive_and_first_mount_wins() {
    let high = temp_dir("high");
    let low = temp_dir("low");
    fs::create_dir_all(high.join("Data")).unwrap();
    fs::create_dir_all(low.join("data")).unwrap();
    fs::write(high.join("Data/Test.ini"), b"high").unwrap();
    fs::write(low.join("data/test.ini"), b"low").unwrap();

    let mut vfs = VirtualFileSystem::default();
    vfs.mount_directory(&high).unwrap();
    vfs.mount_directory(&low).unwrap();
    assert_eq!(vfs.read("DATA\\TEST.INI").unwrap(), Some(b"high".to_vec()));
    assert!(vfs.exists("data/test.ini"));
    assert_eq!(vfs.len(), 1);

    fs::remove_dir_all(high).unwrap();
    fs::remove_dir_all(low).unwrap();
}

#[test]
fn traversal_paths_and_absolute_paths_are_not_indexed_as_virtual_files() {
    let root = temp_dir("traversal");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("safe.txt"), b"safe").unwrap();
    let mut vfs = VirtualFileSystem::default();
    vfs.mount_directory(&root).unwrap();
    assert_eq!(vfs.read("../safe.txt").unwrap(), None);
    assert_eq!(vfs.read("safe.txt").unwrap(), Some(b"safe".to_vec()));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn sorted_archive_discovery_is_recursive_and_case_insensitive() {
    let root = temp_dir("archive-recursive");
    fs::create_dir_all(root.join("nested")).unwrap();
    fs::write(root.join("nested").join("W3D.BIG"), b"").unwrap();
    fs::write(root.join("PatchZH.big"), b"").unwrap();
    let sorted = sorted_big_archives(&root).unwrap();
    assert_eq!(sorted.len(), 2);
    assert!(sorted[0].ends_with("PatchZH.big"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn duplicate_zero_hour_ini_archive_is_not_mounted() {
    let root = temp_dir("duplicate-inizh");
    fs::create_dir_all(root.join("Data/INI")).unwrap();
    fs::write(root.join("INIZH.big"), b"root").unwrap();
    fs::write(root.join("Data/INI/INIZH.big"), b"duplicate").unwrap();
    let archives = sorted_big_archives(&root).unwrap();
    assert_eq!(archives.len(), 1);
    assert!(archives[0].ends_with("INIZH.big"));
    assert_eq!(archives[0].parent(), Some(root.as_path()));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn required_archive_validation_is_case_insensitive() {
    let root = temp_dir("validate");
    fs::create_dir_all(&root).unwrap();
    for name in ["textures.big", "terrain.big", "w3d.big", "audio.big"] {
        fs::write(root.join(name), b"").unwrap();
    }
    assert!(
        validate_required_archives(
            &root,
            "Generals",
            &["Textures.big", "Terrain.big", "W3D.big", "Audio.big"],
        )
        .is_ok()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn asset_locations_validate_required_archives_recursively() {
    let root = temp_dir("asset-validation");
    let generals = root.join("generals");
    let zero_hour = root.join("zero-hour");
    fs::create_dir_all(generals.join("Data")).unwrap();
    fs::create_dir_all(zero_hour.join("Data/INI")).unwrap();
    for name in ["Textures.big", "Terrain.big", "W3D.big", "Audio.big"] {
        fs::write(generals.join(name), b"").unwrap();
    }
    for name in ["TexturesZH.big", "W3DZH.big", "INIZH.big"] {
        fs::write(zero_hour.join(name), b"").unwrap();
    }
    // Retail installs may also contain this duplicate; upstream deliberately skips it.
    fs::write(zero_hour.join("Data/INI/INIZH.big"), b"").unwrap();

    let locations = AssetLocations {
        generals_dir: generals.clone(),
        zero_hour_dir: zero_hour.clone(),
        mods_dir: root.join("mods"),
        user_maps_dir: None,
    };
    assert!(locations.validate().is_ok());

    fs::remove_file(generals.join("W3D.big")).unwrap();
    assert!(matches!(
        locations.validate(),
        Err(VfsError::MissingRequiredArchive {
            game: "Generals",
            archive: "W3D.big",
            ..
        })
    ));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn normalization_rejects_parent_traversal() {
    assert_eq!(normalize_vfs_path("../outside.ini"), "");
    assert_eq!(
        normalize_vfs_path("Data/./INI/Test.INI"),
        "data/ini/test.ini"
    );
}
fn write_big_archive(path: &Path, virtual_name: &str, payload: &[u8]) {
    let name = virtual_name.as_bytes();
    let first_data_offset = 16 + 8 + name.len() + 1;
    let archive_size = first_data_offset + payload.len();
    let mut bytes = Vec::with_capacity(archive_size);
    bytes.extend_from_slice(b"BIGF");
    bytes.extend_from_slice(&u32::try_from(archive_size).unwrap().to_le_bytes());
    bytes.extend_from_slice(&1_u32.to_be_bytes());
    bytes.extend_from_slice(&u32::try_from(first_data_offset).unwrap().to_be_bytes());
    bytes.extend_from_slice(&u32::try_from(first_data_offset).unwrap().to_be_bytes());
    bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
    bytes.extend_from_slice(name);
    bytes.push(0);
    bytes.extend_from_slice(payload);
    fs::write(path, bytes).unwrap();
}

#[test]
fn asset_mount_order_applies_mod_maps_zero_hour_and_generals_precedence() {
    let root = temp_dir("asset-order");
    let mods = root.join("mods");
    let maps = root.join("user-maps");
    let zero_hour = root.join("zero-hour");
    let generals = root.join("generals");
    fs::create_dir_all(mods.join("Data")).unwrap();
    fs::create_dir_all(&maps).unwrap();
    fs::create_dir_all(&zero_hour).unwrap();
    fs::create_dir_all(&generals).unwrap();

    fs::write(mods.join("Data/priority.txt"), b"mod loose").unwrap();
    fs::write(maps.join("user.map"), b"user map").unwrap();
    write_big_archive(&mods.join("a.big"), "Data/mod-archive.txt", b"earlier");
    write_big_archive(&mods.join("z.big"), "Data/mod-archive.txt", b"later");
    write_big_archive(
        &zero_hour.join("PatchZH.big"),
        "Data/game-data.txt",
        b"patch",
    );
    write_big_archive(
        &zero_hour.join("TexturesZH.big"),
        "Data/game-data.txt",
        b"zero hour",
    );
    write_big_archive(
        &generals.join("Textures.big"),
        "Data/game-data.txt",
        b"generals",
    );

    let locations = AssetLocations {
        generals_dir: generals.clone(),
        zero_hour_dir: zero_hour.clone(),
        mods_dir: mods,
        user_maps_dir: Some(maps),
    };
    let mut vfs = VirtualFileSystem::default();
    vfs.mount_asset_locations(&locations).unwrap();

    assert_eq!(
        vfs.read("data/priority.txt").unwrap(),
        Some(b"mod loose".to_vec())
    );
    assert_eq!(
        vfs.read("DATA/MOD-ARCHIVE.TXT").unwrap(),
        Some(b"later".to_vec())
    );
    assert_eq!(vfs.read("user.map").unwrap(), Some(b"user map".to_vec()));
    assert_eq!(
        vfs.read("data/game-data.txt").unwrap(),
        Some(b"patch".to_vec())
    );

    drop(vfs);
    fs::remove_dir_all(root).unwrap();
}
