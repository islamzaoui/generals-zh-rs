//! `Mouse` cursor blocks from `Mouse.ini`.
//!
//! Ported from: `Core/GameEngine/Source/GameClient/Input/Mouse.cpp`
//! (`Mouse::parseMouseDefinition`, `CursorInfo` field table).

sage_ini::ini_block! {
    /// One mouse cursor definition.
    pub struct MouseCursor : "Mouse" {
        /// Text shown beside the cursor.
        "CursorText" => cursor_text: String, text = String::new();
        /// Color of the cursor text.
        "CursorTextColor" => cursor_text_color: [u8; 4], rgba = [255u8, 255, 255, 255];
        /// Color of the cursor text while dragging.
        "CursorTextDropColor" => cursor_text_drop_color: [u8; 4], rgba = [255u8, 255, 255, 255];
        /// 3D model drawn as the cursor, when the cursor is model based.
        "W3DModel" => w3d_model: String, text = String::new();
        /// Animation played on the cursor model.
        "W3DAnim" => w3d_anim: String, text = String::new();
        /// Scale applied to the cursor model.
        "W3DScale" => w3d_scale: f32, decimal(0.0, 1000.0) = 1.0;
        /// Whether the animation loops.
        "Loop" => loop_animation: bool, boolean = true;
        /// 2D image used as the cursor.
        "Image" => image: String, text = String::new();
        /// Texture used as the cursor.
        "Texture" => texture: String, text = String::new();
        /// Cursor hot spot in image pixels.
        "HotSpot" => hot_spot: [i32; 2], icoord2 = [16i32, 16];
        /// Number of animation frames.
        "Frames" => frames: i32, integer(0, 1000) = 1;
        /// Frames per second for the animation.
        "FPS" => fps: f32, decimal(0.0, 240.0) = 20.0;
        /// Number of cursor directions for oriented cursor types.
        "Directions" => directions: i32, integer(1, 8) = 1;
    }
}
