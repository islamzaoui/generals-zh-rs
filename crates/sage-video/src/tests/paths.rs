//! `open()` path-resolution tests (upstream `BinkVideoPlayer::open` candidate order).

use crate::{ClipKind, VideoEntry, VideoPlayer};

use super::MapSource;

#[test]
fn candidates_follow_mod_then_language_then_generic() {
    let mut player = VideoPlayer::new();
    assert_eq!(player.language(), "english");
    assert_eq!(
        player.movie_candidates("EA_logo"),
        vec![
            "Data/english/Movies/EA_logo.bik",
            "Data/Movies/EA_logo.bik",
        ]
    );

    player.set_mod_dir(Some("mods/somemod/".to_owned()));
    player.set_language("german");
    assert_eq!(
        player.movie_candidates("EA_logo.bik"),
        vec![
            "mods/somemod/Data/Movies/EA_logo.bik",
            "Data/german/Movies/EA_logo.bik",
            "Data/Movies/EA_logo.bik",
        ],
        "a trailing extension is stripped before .bik is appended again"
    );
}

#[test]
fn localized_movie_is_found_by_its_ini_stem() {
    let mut player = VideoPlayer::new();
    player.add_video(VideoEntry::new("Intro", "intro", ""));
    let source = MapSource {
        files: vec![(
            "Data/english/Movies/intro.bik".to_owned(),
            super::bink_header(8, 8, 4, 15),
        )],
    };
    match player.can_open(&source, "Intro").unwrap() {
        ClipKind::Bink(header) => assert_eq!(header.frame_count, 4),
        other @ ClipKind::Sage(_) => panic!("expected a Bink movie, got {other:?}"),
    }
}

#[test]
fn mod_movie_wins_over_the_localized_one() {
    let mut player = VideoPlayer::new();
    player.set_mod_dir(Some("mods/somemod".to_owned()));
    player.add_video(VideoEntry::new("Intro", "intro", ""));
    let source = MapSource {
        files: vec![
            (
                "Data/english/Movies/intro.bik".to_owned(),
                super::bink_header(8, 8, 4, 15),
            ),
            (
                "mods/somemod/Data/Movies/intro.bik".to_owned(),
                super::bink_header(16, 16, 9, 15),
            ),
        ],
    };
    match player.can_open(&source, "Intro").unwrap() {
        ClipKind::Bink(header) => assert_eq!(header.frame_count, 9, "the mod copy wins"),
        other @ ClipKind::Sage(_) => panic!("expected a Bink movie, got {other:?}"),
    }
}

#[test]
fn generic_movie_and_registered_paths_still_resolve() {
    let mut player = VideoPlayer::new();
    player.add_video(VideoEntry::new("Intro", "intro", ""));
    player.add_video(VideoEntry::new("Clip", "Movies/Clip.sagevid", ""));
    let source = MapSource {
        files: vec![
            (
                "Data/Movies/intro.bik".to_owned(),
                super::bink_header(8, 8, 4, 15),
            ),
            (
                "Movies/Clip.sagevid".to_owned(),
                super::sage_clip(1, 1, 10, &[[255, 0, 0, 255]]),
            ),
        ],
    };
    assert!(matches!(
        player.can_open(&source, "Intro"),
        Ok(ClipKind::Bink(_))
    ));
    assert!(matches!(
        player.can_open(&source, "Clip"),
        Ok(ClipKind::Sage(_))
    ));
}
