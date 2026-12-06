//! Launcher font discovery, CPU atlas preparation, and per-device texture upload.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use game_client::GameClientUi;
use sage_ini::{IniPreprocessor, parse_document, parse_preprocessed};
use sage_platform::PlatformFontRasterizer;
use sage_ui::ini::language::GlobalLanguage;
use sage_ui::{FontConfiguration, FontKey, FontLibrary, FontSpec, ResolutionFontSizeMethod};
use sage_vfs::VirtualFileSystem;
use tracing::{debug, warn};

use crate::ui_assets::UiImageAssets;

/// CPU font atlases built from the mounted Main Menu's actual font requirements.
pub struct UiFontAssets {
    library: FontLibrary,
    configuration: FontConfiguration,
    keys: Vec<FontKey>,
}

impl UiFontAssets {
    /// Discovers font resources and rasterizes every character used by the loaded UI.
    #[must_use]
    pub fn load(vfs: &VirtualFileSystem, ui: &GameClientUi, size: [u32; 2]) -> Self {
        let language = load_language(vfs);
        let configuration = configuration_for_language(language.as_ref());

        let mut required = BTreeSet::<FontKey>::new();
        required.insert(configuration.default_window_font.clone());
        required.insert(configuration.tooltip_font.clone());
        let mut characters = BTreeSet::<char>::new();
        characters.extend((32_u8..=126).map(char::from));
        characters.extend(['\u{fffd}', '?', '\n', '\t']);

        for id in ui.window_manager().draw_order() {
            let Some(window) = ui.window_manager().window(id) else {
                continue;
            };
            if ui.window_manager().is_hidden(id) {
                continue;
            }
            let label = ui
                .window_manager()
                .gadget(id)
                .map_or("", |gadget| gadget.label());
            characters.extend(label.chars());
            characters.extend(window.definition().tooltip_label.chars());

            let spec = window.definition().font.as_ref().or_else(|| {
                ui.window_manager()
                    .layout_defaults(window.layout())
                    .and_then(|defaults| defaults.font.as_ref())
            });
            if let Some(spec) = spec {
                if let Some(key) = resolve_font_key(spec, &configuration, size) {
                    required.insert(key);
                }
            }
        }

        let characters = characters.into_iter().collect::<Vec<_>>();
        let mut rasterizer = PlatformFontRasterizer::new();
        let mut library = FontLibrary::default();
        let mut loaded = Vec::new();
        let mut registered = BTreeSet::new();

        for key in required {
            let registration = (key.face.clone(), key.bold);
            if !registered.contains(&registration) {
                let Some(bytes) = find_font_bytes(vfs, &key.face, key.bold, &configuration) else {
                    warn!(
                        face = key.face,
                        bold = key.bold,
                        "No font file found for UI face"
                    );
                    continue;
                };
                if let Err(failure) = rasterizer.register_font_bytes(&key.face, key.bold, bytes) {
                    warn!(face = key.face, %failure, "Could not register UI font face");
                    continue;
                }
                registered.insert(registration);
            }

            match library.load(key.clone(), &characters, &mut rasterizer, 2048, 2048, 1) {
                Ok(_) => loaded.push(key),
                Err(failure) => {
                    warn!(face = key.face, size = key.point_size, %failure, "Could not build UI glyph atlas");
                }
            }
        }

        debug!(
            font_count = loaded.len(),
            glyph_count = characters.len(),
            "UI font atlases prepared"
        );
        Self {
            library,
            configuration,
            keys: loaded,
        }
    }

    /// Returns the CPU font library used to layout WND labels.
    #[must_use]
    pub const fn library(&self) -> &FontLibrary {
        &self.library
    }

    /// Returns the active `GlobalLanguage` font scaling and wrapping configuration.
    #[must_use]
    pub const fn configuration(&self) -> &FontConfiguration {
        &self.configuration
    }

    /// Uploads all prepared font atlases for the current renderer/device.
    pub fn upload_gpu(
        &self,
        renderer: &game_client::GameClientRenderer,
        images: &mut UiImageAssets,
    ) {
        for key in &self.keys {
            let Some(atlas) = self.library.get(key) else {
                continue;
            };
            if let Err(failure) = images.upload_font_atlas(renderer, key, atlas) {
                warn!(face = key.face, %failure, "Could not upload UI font atlas");
            }
        }
    }
}

/// Builds the font configuration from the mounted `GlobalLanguage` definition, if any.
fn configuration_for_language(language: Option<&GlobalLanguage>) -> FontConfiguration {
    let mut configuration = FontConfiguration::default();
    if let Some(language) = language {
        if !language.unicode_font_name.trim().is_empty() {
            if let Ok(key) = FontKey::new(&language.unicode_font_name, 12, false) {
                configuration.default_window_font = key.clone();
                configuration.default_display_string_font = key;
            }
        }
        if language.resolution_font_adjustment > 0.0 {
            configuration.resolution_adjustment = language.resolution_font_adjustment;
        }
        configuration.use_hard_word_wrap = language.use_hard_word_wrap;
        configuration.resolution_method = match language
            .resolution_font_size_method
            .trim()
            .to_ascii_uppercase()
            .as_str()
        {
            "CLASSIC" => ResolutionFontSizeMethod::Classic,
            "STRICT" => ResolutionFontSizeMethod::Strict,
            "BALANCED" => ResolutionFontSizeMethod::Balanced,
            _ => ResolutionFontSizeMethod::ClassicNoCeiling,
        };
        if !language.local_font_file.trim().is_empty() {
            configuration
                .local_font_files
                .push(language.local_font_file.clone());
        }
    }
    configuration
}

fn resolve_font_key(
    spec: &FontSpec,
    configuration: &FontConfiguration,
    size: [u32; 2],
) -> Option<FontKey> {
    let point_size = configuration
        .adjusted_point_size(spec.size, size[0].max(1), size[1].max(1), None)
        .unwrap_or(spec.size);
    FontKey::new(&spec.name, point_size, spec.bold).ok()
}

fn load_language(vfs: &VirtualFileSystem) -> Option<GlobalLanguage> {
    let path = vfs
        .virtual_paths()
        .find(|path| path.ends_with("/language.ini") || path == &"language.ini")?;
    let bytes = vfs.read(path).ok()??;
    let source = String::from_utf8_lossy(&bytes);
    let expanded = IniPreprocessor::default()
        .preprocess_with_loader(path, &source, |include| {
            vfs.read(include)
                .map(|bytes| bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
                .map_err(|failure| failure.to_string())
        })
        .ok()?;
    let document = parse_preprocessed(&expanded).ok()?;
    parse_document::<GlobalLanguage>(&document)
        .ok()?
        .into_iter()
        .next()
        .map(|entry| entry.value)
}

fn find_font_bytes(
    vfs: &VirtualFileSystem,
    face: &str,
    bold: bool,
    configuration: &FontConfiguration,
) -> Option<Vec<u8>> {
    for requested in &configuration.local_font_files {
        if let Some(bytes) = read_font_vfs(vfs, requested) {
            return Some(bytes);
        }
        if let Ok(bytes) = fs::read(requested) {
            return Some(bytes);
        }
    }

    if let Some(bytes) = find_matching_vfs_font(vfs, face, bold) {
        return Some(bytes);
    }

    system_font_candidates(face, bold)
        .into_iter()
        .find_map(|path| fs::read(path).ok())
}

fn read_font_vfs(vfs: &VirtualFileSystem, requested: &str) -> Option<Vec<u8>> {
    let normalized = sage_vfs::normalize_vfs_path(requested);
    if let Ok(Some(bytes)) = vfs.read(&normalized) {
        return Some(bytes);
    }
    let filename = normalized.rsplit('/').next()?;
    let path = vfs.virtual_paths().find(|path| {
        path.rsplit('/')
            .next()
            .is_some_and(|entry| entry.eq_ignore_ascii_case(filename))
    })?;
    vfs.read(path).ok()?
}

fn find_matching_vfs_font(vfs: &VirtualFileSystem, face: &str, bold: bool) -> Option<Vec<u8>> {
    let wanted = normalize_face(face);
    let mut candidates = vfs
        .virtual_paths()
        .filter(|path| {
            Path::new(path).extension().is_some_and(|extension| {
                let extension = extension.to_string_lossy();
                extension.eq_ignore_ascii_case("ttf")
                    || extension.eq_ignore_ascii_case("otf")
                    || extension.eq_ignore_ascii_case("ttc")
            })
        })
        .collect::<Vec<_>>();
    candidates.sort_by_key(|path| {
        let filename = Path::new(path)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let normalized = normalize_face(&filename);
        let is_bold = normalized.contains("bold");
        (
            normalized != wanted && !normalized.starts_with(&wanted),
            bold != is_bold,
            path.to_owned(),
        )
    });
    candidates
        .into_iter()
        .find_map(|path| vfs.read(path).ok().flatten())
}

fn system_font_candidates(face: &str, bold: bool) -> Vec<PathBuf> {
    let name = normalize_face(face);
    let mut paths = Vec::new();
    if let Some(windows) = std::env::var_os("WINDIR") {
        let fonts = PathBuf::from(windows).join("Fonts");
        if name.contains("times") {
            paths.push(fonts.join(if bold { "timesbd.ttf" } else { "times.ttf" }));
        } else if name.contains("tahoma") {
            paths.push(fonts.join(if bold { "tahomabd.ttf" } else { "tahoma.ttf" }));
        } else {
            paths.push(fonts.join(if bold { "arialbd.ttf" } else { "arial.ttf" }));
            paths.push(fonts.join(if bold { "arialbi.ttf" } else { "ariali.ttf" }));
        }
    }
    if name.contains("times") {
        paths.push(PathBuf::from(if bold {
            "/usr/share/fonts/truetype/liberation2/LiberationSerif-Bold.ttf"
        } else {
            "/usr/share/fonts/truetype/liberation2/LiberationSerif-Regular.ttf"
        }));
        paths.push(PathBuf::from(
            "/System/Library/Fonts/Supplemental/Times New Roman.ttf",
        ));
    } else if name.contains("arial") || name.contains("helvetica") {
        paths.push(PathBuf::from(if bold {
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Bold.ttf"
        } else {
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf"
        }));
        paths.push(PathBuf::from(
            "/System/Library/Fonts/Supplemental/Arial.ttf",
        ));
    }
    paths.push(PathBuf::from(if bold {
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
    } else {
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
    }));
    paths
}

fn normalize_face(face: &str) -> String {
    face.chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect()
}
