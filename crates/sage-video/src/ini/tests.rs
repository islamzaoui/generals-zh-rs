//! Behavioural tests for the `Video` INI table.

use sage_ini::block::{IniBlockDef, ParseError, parse_block};

use super::Video;

fn parse<T: IniBlockDef>(source: &str) -> Result<T, ParseError> {
    let document = sage_ini::parse_ini(source, "test.ini").expect("tokenizes");
    assert_eq!(document.blocks.len(), 1, "expected one block");
    parse_block::<T>(&document.blocks[0])
}

#[test]
fn video_table_loads_filename_and_comment() {
    let video =
        parse::<Video>("Video AmericasIntro\nFilename = AmericasIntro.vp6\nComment = intro\nEnd\n")
            .unwrap();
    assert_eq!(video.filename, "AmericasIntro.vp6");
    assert_eq!(video.comment, "intro");
}
