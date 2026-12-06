//! `Video` blocks from `Video.ini`.
//!
//! Ported from: `Core/GameEngine/Source/Common/INI/INIVideo.cpp`
//! (`INI::parseVideoDefinition`) and `Core/GameEngine/Source/GameClient/VideoPlayer.cpp`
//! (`TheVideoFieldParse`).

sage_ini::ini_block! {
    /// One playable video definition.
    pub struct Video : "Video" {
        /// Video file name, relative to the VFS.
        "Filename" => filename: String, text = String::new();
        /// Editor comment; kept for round-tripping the block.
        "Comment" => comment: String, text = String::new();
    }
}
