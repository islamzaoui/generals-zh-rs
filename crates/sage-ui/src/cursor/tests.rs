//! Regression tests for the Mouse.ini cursor texture-sequence contract.

use super::*;

fn definition() -> CursorDefinition {
    CursorDefinition {
        name: "ARROW".to_owned(),
        cursor_text: String::new(),
        cursor_text_color: [0; 4],
        cursor_text_drop_color: [0; 4],
        w3d_model: String::new(),
        w3d_anim: String::new(),
        w3d_scale: 1.0,
        texture: "ArrowCursor".to_owned(),
        image: "MappedArrow".to_owned(),
        hot_spot: [3, 5],
        frames: 3,
        fps: 10.0,
        looping: true,
        directions: 1,
    }
}

#[test]
fn single_frame_and_animated_texture_names_match_w3d_resource_loading() {
    let cursor = CursorAnimation::new(definition()).expect("cursor");
    assert_eq!(cursor.texture_file(0), "ArrowCursor0000.tga");
    assert_eq!(cursor.texture_file(2), "ArrowCursor0002.tga");
    assert_eq!(cursor.texture_file(100), "ArrowCursor0002.tga");

    let mut single = definition();
    single.frames = 1;
    let cursor = CursorAnimation::new(single).expect("single frame");
    assert_eq!(cursor.texture_file(0), "ArrowCursor.tga");
}

#[test]
fn looping_and_non_looping_frames_use_elapsed_time_and_fps() {
    let cursor = CursorAnimation::new(definition()).expect("cursor");
    let middle = cursor.frame_at(Duration::from_millis(250));
    assert_eq!(middle.index, 2);
    assert_eq!(middle.texture_file, "ArrowCursor0002.tga");
    assert_eq!(middle.hot_spot, [3, 5]);

    let wrapped = cursor.frame_at(Duration::from_millis(350));
    assert_eq!(wrapped.index, 0);

    let mut once = definition();
    once.looping = false;
    let cursor = CursorAnimation::new(once).expect("non-looping cursor");
    assert_eq!(cursor.frame_at(Duration::from_secs(20)).index, 2);
}

#[test]
fn zero_fps_keeps_the_first_frame_visible() {
    let mut fixed = definition();
    fixed.fps = 0.0;
    let cursor = CursorAnimation::new(fixed).expect("static cursor");
    assert_eq!(cursor.frame_at(Duration::from_secs(30)).index, 0);
}

#[test]
fn cursor_definition_enforces_native_frame_and_direction_limits() {
    let mut invalid = definition();
    invalid.frames = 0;
    assert_eq!(
        CursorAnimation::new(invalid),
        Err(CursorError::InvalidFrameCount)
    );

    let mut long_sequence = definition();
    long_sequence.frames = MAX_CURSOR_FRAMES + 1;
    let clamped = CursorAnimation::new(long_sequence).expect("frame count is clamped");
    assert_eq!(clamped.definition().frames, MAX_CURSOR_FRAMES);

    let mut invalid = definition();
    invalid.directions = MAX_CURSOR_DIRECTIONS + 1;
    assert_eq!(
        CursorAnimation::new(invalid),
        Err(CursorError::InvalidDirectionCount)
    );

    let mut invalid = definition();
    invalid.fps = f32::NAN;
    assert_eq!(
        CursorAnimation::new(invalid),
        Err(CursorError::InvalidFps)
    );
}

#[test]
fn cursor_collection_resolves_names_without_overwriting() {
    let cursor = CursorAnimation::new(definition()).expect("cursor");
    let mut collection = CursorCollection::default();
    collection.insert(cursor.clone()).expect("insert");
    assert!(collection.get("arrow").is_some());
    assert_eq!(collection.len(), 1);
    assert_eq!(
        collection.insert(cursor),
        Err(CursorError::DuplicateName("ARROW".to_owned()))
    );
}


#[test]
fn cursor_fps_is_clamped_to_the_mouse_ini_limit_and_defaults_match_mouse() {
    let mut fast = definition();
    fast.fps = 500.0;
    let cursor = CursorAnimation::new(fast).expect("fps is clamped");
    assert_eq!(cursor.definition().fps, 240.0);

    let defaults = CursorDefinition::default();
    assert_eq!(defaults.hot_spot, [16, 16]);
    assert_eq!(defaults.frames, 1);
    assert_eq!(defaults.fps, 20.0);
    assert!(defaults.looping);
}
