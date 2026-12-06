//! Behavioural tests for the UI-owned INI tables (`MappedImage`, `Language`).

use sage_ini::block::{IniBlockDef, ParseError, parse_block};
use sage_ini::value::FieldError;

use super::{GlobalLanguage, MappedImageDefinition};

fn parse<T: IniBlockDef>(source: &str) -> Result<T, ParseError> {
    let document = sage_ini::parse_ini(source, "test.ini").expect("tokenizes");
    assert_eq!(document.blocks.len(), 1, "expected one block");
    parse_block::<T>(&document.blocks[0])
}

#[test]
fn mapped_image_reads_atlas_coordinates_and_status() {
    let image = parse::<MappedImageDefinition>(
        "MappedImage Buttons/Ok\nTexture = buttons.tga\nTextureWidth = 256\nTextureHeight = 128\nCoords = Left:0 Top:0 Right:32 Bottom:32\nStatus = ENABLED DRAWABLE\nEnd\n",
    )
    .unwrap();
    assert_eq!(image.texture, "buttons.tga");
    assert_eq!(image.texture_width, 256);
    assert_eq!(image.coords, [0, 0, 32, 32]);
    assert_eq!(image.status.len(), 2);

    let bad = parse::<MappedImageDefinition>("MappedImage I\nCoords = Left:0 Top:0\nEnd\n")
        .unwrap_err();
    assert!(matches!(
        bad,
        ParseError::Field {
            value: FieldError::Coordinate { expected: 4, .. },
            ..
        }
    ));
}

#[test]
fn language_table_loads_its_scalars() {
    let language = parse::<GlobalLanguage>(
        "Language\nUnicodeFontName = Arial Unicode MS\nResolutionFontAdjustment = 4\nUseHardWordWrap = Yes\nMilitaryCaptionSpeed = 30\nEnd\n",
    )
    .unwrap();
    assert_eq!(language.unicode_font_name, "Arial Unicode MS");
    assert_eq!(language.resolution_font_adjustment, 4.0);
    assert!(language.use_hard_word_wrap);
    assert_eq!(language.military_caption_speed, 30);
}
