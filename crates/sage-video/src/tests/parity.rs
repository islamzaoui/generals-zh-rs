//! Surface-parity tests: `load`, stream list navigation, `close`, provider notification.

use crate::{VideoEntry, VideoPlayer};

use super::{MapSource, clip_source};

#[test]
fn load_opens_like_open() {
    let source = clip_source();
    let mut player = VideoPlayer::new();
    player.add_video(VideoEntry::new("Intro", "Movies/Intro.sagevid", ""));
    let stream = player.load(&source, "Intro").unwrap();
    assert_eq!(stream.name(), "Intro");
    assert_eq!(stream.frame_count(), 2);
    assert_eq!(player.stream_count(), 1);
}

#[test]
fn streams_can_be_walked_and_closed_by_index() {
    let source = clip_source();
    let mut player = VideoPlayer::new();
    player.add_video(VideoEntry::new("Intro", "Movies/Intro.sagevid", ""));
    player.open(&source, "Intro").unwrap();
    player.open(&source, "Intro").unwrap();
    assert_eq!(player.stream_count(), 2);
    assert!(player.next_stream(0).is_some());
    assert!(player.next_stream(1).is_none());
    assert_eq!(player.stream_at(1).unwrap().name(), "Intro");

    assert!(player.close_stream(0));
    assert_eq!(player.stream_count(), 1);
    assert!(player.first_stream().unwrap().is_frame_ready());
    assert!(!player.close_stream(9), "closing a missing stream is a no-op");
}

#[test]
fn losing_the_audio_provider_suspends_stream_audio() {
    let mut player = VideoPlayer::new();
    player.add_video(VideoEntry::new("Synthetic", "Movies/synthetic.bik", ""));
    let source = MapSource {
        files: vec![(
            "Movies/synthetic.bik".to_owned(),
            super::SYNTHETIC_BIK.to_vec(),
        )],
    };
    player.open(&source, "Synthetic").unwrap();
    player.first_stream().unwrap().frame_decompress().unwrap();
    assert_eq!(player.first_stream().unwrap().take_audio().len(), 1);

    player.notify_video_player_of_new_provider(false);
    assert!(!player.audio_provider_valid());
    player.first_stream().unwrap().frame_next();
    player.first_stream().unwrap().frame_decompress().unwrap();
    assert!(
        player.first_stream().unwrap().take_audio().is_empty(),
        "no provider, no audio (upstream clears the Bink sound track)"
    );

    player.notify_video_player_of_new_provider(true);
    assert!(player.audio_provider_valid());
    player.first_stream().unwrap().frame_next();
    player.first_stream().unwrap().frame_decompress().unwrap();
    assert_eq!(player.first_stream().unwrap().take_audio().len(), 1);
}

#[test]
fn a_closed_stream_reports_finished_and_refuses_frames() {
    let source = clip_source();
    let mut player = VideoPlayer::new();
    player.add_video(VideoEntry::new("Intro", "Movies/Intro.sagevid", ""));
    player.open(&source, "Intro").unwrap();
    let stream = player.first_stream().unwrap();
    stream.close();
    assert!(stream.is_closed());
    assert!(stream.is_finished());
    assert!(stream.frame_decompress().is_err());
}
