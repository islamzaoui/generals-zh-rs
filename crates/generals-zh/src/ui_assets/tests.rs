use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

use sage_ui::{ImageRect, MappedImage, MappedImageStatus};
use sage_vfs::VirtualFileSystem;

use super::UiImageAssets;

fn temporary_asset_root() -> std::path::PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is after the Unix epoch")
        .as_nanos();
    // Some sandboxed Windows test hosts deny writes to the OS temp directory,
    // so keep scratch data inside the workspace target directory instead.
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp")
        .join("ui-assets");
    fs::create_dir_all(&root).expect("workspace test scratch directory is writable");
    root.join(format!(
        "generals-zh-control-bar-schemes-{}-{stamp}",
        std::process::id()
    ))
}

#[test]
fn mounted_control_bar_schemes_are_loaded_and_gen_arrow_resolves_to_a_mapped_image() {
    let root = temporary_asset_root();
    let default_directory = root.join("Data/INI/Default/ControlBarScheme");
    let scheme_directory = root.join("Data/INI/ControlBarScheme");
    fs::create_dir_all(&default_directory).unwrap();
    fs::create_dir_all(&scheme_directory).unwrap();

    fs::write(
        default_directory.join("Default.ini"),
        "ControlBarScheme Default\nSide = Observer\nScreenCreationRes = X:800 Y:600\nGenArrow = DefaultArrow\nEnd\n",
    )
    .unwrap();
    fs::write(
        scheme_directory.join("America.ini"),
        "ControlBarScheme America\nSide = America\nScreenCreationRes = X:1920 Y:1080\nGenArrow = AmericaArrow\nEnd\nControlBarScheme AmericaSmall\nSide = AmericaSmall\nScreenCreationRes = X:800 Y:600\nGenArrow = AmericaSmallArrow\nEnd\n",
    )
    .unwrap();

    let mut vfs = VirtualFileSystem::default();
    vfs.mount_directory(&root).unwrap();
    let mut assets = UiImageAssets::load(&vfs);

    assert_eq!(assets.control_bar_schemes().len(), 3);
    assert_eq!(
        assets
            .control_bar_scheme("America", false)
            .map(|scheme| scheme.name.as_str()),
        Some("America")
    );
    assert_eq!(
        assets
            .control_bar_scheme("America", true)
            .and_then(|scheme| scheme.gen_arrow.as_deref()),
        Some("AmericaSmallArrow")
    );
    assert_eq!(
        assets
            .control_bar_scheme("UnknownSide", false)
            .map(|scheme| scheme.name.as_str()),
        Some("Default")
    );

    assets
        .images
        .insert(
            MappedImage::new(
                "AmericaArrow",
                "ui/arrow.tga",
                [16, 16],
                ImageRect {
                    left: 0,
                    top: 0,
                    right: 16,
                    bottom: 16,
                },
                MappedImageStatus::default(),
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        assets
            .control_bar_arrow("America", false)
            .map(|image| image.name.as_str()),
        Some("AmericaArrow")
    );
    let arrow_config = assets
        .control_bar_arrow_config("America", false)
        .expect("the selected scheme image becomes a ControlBarArrow config");
    assert_eq!(arrow_config.name, "AmericaArrow");
    assert_eq!(arrow_config.width, 16);
    assert_eq!(arrow_config.height, 16);

    fs::remove_dir_all(root).unwrap();
}
