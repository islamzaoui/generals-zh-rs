//! Behavioural tests for the container probing, stream adapters, and player.

mod parity;
mod paths;
mod transcode;

use std::time::Duration;

use crate::{
    BinkHeader, ClipKind, PixelFormat, SAGE_VIDEO_MAGIC, SageClip, VideoBuffer, VideoEntry,
    VideoError, VideoPlayer, VideoSource, probe,
};

/// Builds a synthetic `SAGEVID` clip with `frames` solid-colour RGBA frames.
fn sage_clip(width: u32, height: u32, fps: u32, colors: &[[u8; 4]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&SAGE_VIDEO_MAGIC);
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes.extend_from_slice(&width.to_le_bytes());
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.extend_from_slice(&fps.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&u32::try_from(colors.len()).unwrap().to_le_bytes());
    for color in colors {
        let length = width * height * 4;
        bytes.extend_from_slice(&length.to_le_bytes());
        for _ in 0..width * height {
            bytes.extend_from_slice(color);
        }
    }
    bytes
}

/// Builds a synthetic Bink header in the real on-disk layout: signature, stored file size,
/// frame count, largest frame, a duplicate frame-count word, width, height, fps pair, video
/// flags, and a zero audio-track count. `numerator` is the fps numerator (denominator 1).
fn bink_header(width: u32, height: u32, frames: u32, numerator: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"BIK");
    bytes.push(b'i');
    bytes.extend_from_slice(&1024u32.to_le_bytes());
    bytes.extend_from_slice(&frames.to_le_bytes());
    bytes.extend_from_slice(&512u32.to_le_bytes());
    bytes.extend_from_slice(&frames.to_le_bytes());
    bytes.extend_from_slice(&width.to_le_bytes());
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.extend_from_slice(&numerator.to_le_bytes());
    bytes.extend_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes.extend_from_slice(&0u32.to_le_bytes());
    bytes
}

/// Builds a synthetic Bink header with one stereo DCT audio track at 22050 Hz.
fn bink_header_with_track() -> Vec<u8> {
    let mut bytes = bink_header(16, 16, 3, 10);
    bytes[40..44].copy_from_slice(&1u32.to_le_bytes());
    bytes.extend_from_slice(&1920u32.to_le_bytes()); // maximum decoded size
    bytes.extend_from_slice(&22050u16.to_le_bytes());
    bytes.extend_from_slice(&0x7000u16.to_le_bytes()); // DCT | stereo | 16-bit
    bytes.extend_from_slice(&0u32.to_le_bytes()); // track id
    bytes
}

struct MapSource {
    files: Vec<(String, Vec<u8>)>,
}

impl VideoSource for MapSource {
    fn read(&self, virtual_path: &str) -> Option<Vec<u8>> {
        self.files
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(virtual_path))
            .map(|(_, bytes)| bytes.clone())
    }
}

fn player_with_clip() -> VideoPlayer {
    let mut player = VideoPlayer::new();
    player.add_video(VideoEntry::new("Intro", "Movies/Intro.sagevid", "test"));
    player
}

fn clip_source() -> MapSource {
    MapSource {
        files: vec![(
            "Movies/Intro.sagevid".to_owned(),
            sage_clip(2, 2, 10, &[[255, 0, 0, 255], [0, 255, 0, 255]]),
        )],
    }
}

#[test]
fn bink_header_parses_metadata() {
    let header = BinkHeader::parse(&bink_header(640, 480, 900, 30)).unwrap();
    assert_eq!(header.version, b'i');
    assert_eq!(header.file_size, 1032, "the stored size plus the 8-byte correction");
    assert_eq!(header.width, 640);
    assert_eq!(header.height, 480);
    assert_eq!(header.frame_count, 900);
    assert_eq!(header.audio_tracks.len(), 0);
    assert!((header.frames_per_second() - 30.0).abs() < f32::EPSILON);
}

#[test]
fn bink_header_parses_audio_tracks_and_validates_fields() {
    let header = BinkHeader::parse(&bink_header_with_track()).unwrap();
    assert_eq!(header.audio_tracks.len(), 1);
    let track = header.audio_tracks[0];
    assert_eq!(track.sample_rate, 22050);
    assert!(track.uses_dct());
    assert_eq!(track.channels(), 2);

    // A zeroed fps numerator is not a playable rate.
    let mut bad_fps = bink_header(16, 16, 3, 10);
    bad_fps[28..32].copy_from_slice(&0u32.to_le_bytes());
    assert!(matches!(
        BinkHeader::parse(&bad_fps),
        Err(VideoError::Decode(_))
    ));

    // A largest frame bigger than the whole file is rejected.
    let mut bad_largest = bink_header(16, 16, 3, 10);
    bad_largest[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(
        BinkHeader::parse(&bad_largest),
        Err(VideoError::Decode(_))
    ));

    // Truncated track tables are rejected instead of reading past the buffer.
    let mut truncated = bink_header_with_track();
    truncated.truncate(46);
    assert!(matches!(
        BinkHeader::parse(&truncated),
        Err(VideoError::Decode(_))
    ));
}

#[test]
fn bink_header_rejects_bad_input() {
    assert!(matches!(
        BinkHeader::parse(b"BIK"),
        Err(VideoError::Decode(_))
    ));
    let mut wrong_magic = bink_header(4, 4, 1, 30);
    wrong_magic[0] = b'X';
    assert!(matches!(
        BinkHeader::parse(&wrong_magic),
        Err(VideoError::Decode(_))
    ));
    let empty = bink_header(0, 0, 0, 30);
    assert!(matches!(
        BinkHeader::parse(&empty),
        Err(VideoError::Decode(_))
    ));
}

#[test]
fn sage_clip_round_trips_its_frames() {
    let bytes = sage_clip(2, 2, 12, &[[1, 2, 3, 255], [4, 5, 6, 255], [7, 8, 9, 255]]);
    let clip = SageClip::parse(&bytes).unwrap();
    assert_eq!(clip.header.width, 2);
    assert_eq!(clip.header.frame_count, 3);
    assert!((clip.header.frames_per_second() - 12.0).abs() < f32::EPSILON);
    assert_eq!(clip.frames.len(), 3);
    assert_eq!(clip.frames[1][0], 4);
}

#[test]
fn sage_clip_rejects_truncated_files() {
    let mut bytes = sage_clip(2, 2, 10, &[[1, 2, 3, 255]]);
    bytes.truncate(bytes.len() - 4);
    assert!(matches!(
        SageClip::parse(&bytes),
        Err(VideoError::Decode(_))
    ));

    let mut wrong_version = sage_clip(2, 2, 10, &[[1, 2, 3, 255]]);
    wrong_version[8] = 9;
    assert!(matches!(
        SageClip::parse(&wrong_version),
        Err(VideoError::Decode(_))
    ));
}

#[test]
fn probe_dispatches_by_magic() {
    match probe(&sage_clip(1, 1, 30, &[[0, 0, 0, 255]])).unwrap() {
        ClipKind::Sage(clip) => assert_eq!(clip.header.width, 1),
        other @ ClipKind::Bink(_) => panic!("expected a port clip, got {other:?}"),
    }
    match probe(&bink_header(8, 8, 4, 15)).unwrap() {
        ClipKind::Bink(header) => assert_eq!(header.height, 8),
        other @ ClipKind::Sage(_) => panic!("expected a Bink movie, got {other:?}"),
    }
    assert!(matches!(probe(b"RIFF...."), Err(VideoError::Decode(_))));
    assert_eq!(
        ClipKind::Bink(BinkHeader::parse(&bink_header(8, 8, 4, 15)).unwrap()).frame_count(),
        4
    );
}

#[test]
fn player_registers_and_removes_movies() {
    let mut player = player_with_clip();
    assert_eq!(player.num_videos(), 1);
    assert_eq!(
        player.video("intro").map(|entry| entry.filename.as_str()),
        Some("Movies/Intro.sagevid")
    );
    assert_eq!(
        player.video_at(0).map(|entry| entry.internal_name.as_str()),
        Some("Intro")
    );
    player.remove_video("Intro");
    assert_eq!(player.num_videos(), 0);
    assert!(player.video("Intro").is_none());
}

#[test]
fn opening_an_unregistered_or_missing_movie_fails() {
    let mut player = player_with_clip();
    let source = clip_source();
    assert!(matches!(
        player.open(&source, "Missing"),
        Err(VideoError::UnknownVideo(_))
    ));

    player.add_video(VideoEntry::new("Gone", "Movies/Gone.bik", ""));
    assert!(matches!(
        player.open(&source, "Gone"),
        Err(VideoError::MissingFile(_))
    ));
}

#[test]
fn sage_stream_decodes_and_presents_frames() {
    let source = clip_source();
    let mut player = player_with_clip();
    let stream = player.open(&source, "Intro").unwrap();
    assert_eq!(stream.width(), 2);
    assert_eq!(stream.height(), 2);
    assert_eq!(stream.frame_count(), 2);
    assert_eq!(stream.frame_index(), 0);
    assert!(stream.is_frame_ready());

    stream.frame_decompress().unwrap();
    let mut buffer = VideoBuffer::new(PixelFormat::R8G8B8, 2, 2).unwrap();
    stream.frame_render(&mut buffer).unwrap();
    assert_eq!(buffer.pixel(0, 0), Some([255, 0, 0]));

    stream.frame_next();
    assert!(!stream.is_frame_ready());
    stream.update(Duration::from_millis(40));
    assert!(!stream.is_frame_ready(), "10 fps needs 100 ms");
    stream.update(Duration::from_millis(70));
    assert!(stream.is_frame_ready());

    stream.frame_decompress().unwrap();
    let mut buffer = VideoBuffer::new(PixelFormat::X8R8G8B8, 2, 2).unwrap();
    stream.frame_render(&mut buffer).unwrap();
    assert_eq!(buffer.pixel(1, 1), Some([0, 255, 0]));
    assert_eq!(
        buffer.bytes(),
        &[
            0, 255, 0, 255, 0, 255, 0, 255, 0, 255, 0, 255, 0, 255, 0, 255,
        ],
        "X8R8G8B8 frames retain RGBA channel order and an opaque alpha byte",
    );
    assert!(!stream.is_finished(), "the last frame is still on screen");
    stream.frame_next();
    assert!(stream.is_finished());
}

#[test]
fn seeking_and_rendering_respect_bounds() {
    let source = clip_source();
    let mut player = player_with_clip();
    let stream = player.open(&source, "Intro").unwrap();
    stream.frame_goto(1).unwrap();
    assert_eq!(stream.frame_index(), 1);
    assert!(matches!(
        stream.frame_goto(5),
        Err(VideoError::SeekOutOfRange { .. })
    ));
    assert!(matches!(
        stream.frame_goto(-1),
        Err(VideoError::SeekOutOfRange { .. })
    ));

    // Nothing decompressed yet.
    let mut buffer = VideoBuffer::new(PixelFormat::R8G8B8, 2, 2).unwrap();
    assert!(matches!(
        stream.frame_render(&mut buffer),
        Err(VideoError::Decode(_))
    ));

    stream.frame_decompress().unwrap();
    let mut small = VideoBuffer::new(PixelFormat::R8G8B8, 1, 1).unwrap();
    assert!(matches!(
        stream.frame_render(&mut small),
        Err(VideoError::BufferTooSmall { .. })
    ));
}

#[test]
fn every_pixel_format_receives_the_frame() {
    let source = clip_source();
    let mut player = player_with_clip();
    let stream = player.open(&source, "Intro").unwrap();
    stream.frame_decompress().unwrap();

    let mut rgb565 = VideoBuffer::new(PixelFormat::R5G6B5, 2, 2).unwrap();
    stream.frame_render(&mut rgb565).unwrap();
    assert_eq!(rgb565.pitch(), 4);
    assert_eq!(rgb565.pixel(0, 0), Some([255, 0, 0]));

    let mut rgb555 = VideoBuffer::new(PixelFormat::X1R5G5B5, 2, 2).unwrap();
    stream.frame_render(&mut rgb555).unwrap();
    assert_eq!(rgb555.pixel(0, 1), Some([255, 0, 0]));

    assert!(matches!(
        VideoBuffer::new(PixelFormat::R8G8B8, 0, 4),
        Err(VideoError::InvalidDimensions { .. })
    ));
}

/// Synthetic Bink fixture (`tests/fixtures/synthetic.bik`, 1140 bytes), generated by
/// `tests/fixtures/generate-synthetic.ps1` — a bit-writer written for this port, not EA
/// footage and not an encoder's output. It is a `BIKi` clip, 16x16, 3 keyframes made of
/// FILL blocks with luma rows 200/60, 60/200, then flat 128 with neutral chroma, plus one
/// silent DCT audio track (22050 Hz mono). `FFmpeg`'s decoder reproduces those exact plane
/// values; the assertions below pin the RGBA conversion the decoder crate produces.
const SYNTHETIC_BIK: &[u8] = include_bytes!("../../tests/fixtures/synthetic.bik");

#[test]
fn bink_fixture_decodes_frames_and_audio_end_to_end() {
    let mut player = VideoPlayer::new();
    player.set_volume(0.5);
    player.add_video(VideoEntry::new(
        "Synthetic",
        "Movies/synthetic.bik",
        "generated fixture",
    ));
    let source = MapSource {
        files: vec![("Movies/synthetic.bik".to_owned(), SYNTHETIC_BIK.to_vec())],
    };
    let stream = player.open(&source, "Synthetic").unwrap();
    assert_eq!(stream.width(), 16);
    assert_eq!(stream.height(), 16);
    assert_eq!(stream.frame_count(), 3);
    assert!((stream.audio_volume() - 0.41).abs() < f32::EPSILON);

    stream.frame_decompress().unwrap();
    let mut buffer = VideoBuffer::new(PixelFormat::R8G8B8, 16, 16).unwrap();
    stream.frame_render(&mut buffer).unwrap();
    assert_eq!(buffer.pixel(0, 0), Some([255, 183, 132]));
    assert_eq!(buffer.pixel(0, 8), Some([118, 43, 0]));

    let audio = stream.take_audio();
    assert_eq!(audio.len(), 1);
    assert_eq!(audio[0].sample_rate, 22050);
    assert_eq!(audio[0].channels, 1);
    assert_eq!(audio[0].samples.len(), 2880, "three silent 960-sample DCT blocks");
    assert!(audio[0].samples.iter().all(|sample| *sample == 0));

    stream.frame_next();
    stream.update(Duration::from_millis(150));
    assert!(stream.is_frame_ready(), "remainder kept: 150 ms covers the 100 ms period");
    stream.frame_decompress().unwrap();
    let mut buffer = VideoBuffer::new(PixelFormat::R8G8B8, 16, 16).unwrap();
    stream.frame_render(&mut buffer).unwrap();
    assert_eq!(buffer.pixel(0, 0), Some([6, 72, 134]));

    // The kept 50 ms remainder plus 60 ms reaches the next period.
    stream.frame_next();
    stream.update(Duration::from_millis(60));
    assert!(stream.is_frame_ready());
    stream.frame_decompress().unwrap();
    let mut buffer = VideoBuffer::new(PixelFormat::R8G8B8, 16, 16).unwrap();
    stream.frame_render(&mut buffer).unwrap();
    assert_eq!(buffer.pixel(0, 0), Some([128, 128, 128]));

    // Backward seeks rebuild the sequential decoder.
    stream.frame_goto(0).unwrap();
    stream.frame_decompress().unwrap();
    let mut buffer = VideoBuffer::new(PixelFormat::R8G8B8, 16, 16).unwrap();
    stream.frame_render(&mut buffer).unwrap();
    assert_eq!(buffer.pixel(0, 0), Some([255, 183, 132]));
}

#[test]
fn bink_header_only_probe_reports_metadata() {
    let mut player = VideoPlayer::new();
    player.add_video(VideoEntry::new("Briefing", "Movies/Briefing.bik", ""));
    let source = MapSource {
        files: vec![(
            "Movies/Briefing.bik".to_owned(),
            bink_header(320, 200, 240, 15),
        )],
    };
    match player.can_open(&source, "Briefing").unwrap() {
        ClipKind::Bink(header) => {
            assert_eq!(header.frame_count, 240);
            assert_eq!(header.width, 320);
        }
        other @ ClipKind::Sage(_) => panic!("expected a Bink movie, got {other:?}"),
    }
}

#[test]
fn sage_timing_keeps_the_remainder() {
    let mut player = VideoPlayer::new();
    player.add_video(VideoEntry::new("Triple", "Movies/Triple.sagevid", ""));
    let source = MapSource {
        files: vec![(
            "Movies/Triple.sagevid".to_owned(),
            sage_clip(1, 1, 10, &[[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]]),
        )],
    };
    let stream = player.open(&source, "Triple").unwrap();
    stream.frame_next();
    stream.update(Duration::from_millis(150));
    assert!(stream.is_frame_ready());
    stream.frame_next();
    stream.update(Duration::from_millis(60));
    assert!(
        stream.is_frame_ready(),
        "the 50 ms remainder plus 60 ms reaches the 100 ms period"
    );
}

#[test]
fn upstream_movie_audio_gain_matches_the_bink_formula() {
    use crate::player::bink_stream::upstream_audio_gain;
    assert!((upstream_audio_gain(1.0) - 0.81).abs() < f32::EPSILON);
    assert!((upstream_audio_gain(0.0) - 0.01).abs() < f32::EPSILON);
    assert!((upstream_audio_gain(0.5) - 0.41).abs() < f32::EPSILON);
}

#[test]
fn player_services_streams_only_while_focused() {
    let source = clip_source();
    let mut player = player_with_clip();
    {
        let stream = player.open(&source, "Intro").unwrap();
        stream.frame_next();
    }
    player.lose_focus();
    player.update(Duration::from_millis(500));
    assert!(!player.first_stream().unwrap().is_frame_ready());

    player.regain_focus();
    player.update(Duration::from_millis(120));
    assert!(player.first_stream().unwrap().is_frame_ready());
    assert!(player.is_playing());
}

#[test]
fn closing_and_deinitializing_manage_the_stream_list() {
    let source = clip_source();
    let mut player = player_with_clip();
    player.open(&source, "Intro").unwrap();
    assert_eq!(player.stream_count(), 1);
    player.close_all_streams();
    assert_eq!(player.stream_count(), 0);

    player.open(&source, "Intro").unwrap();
    player.reset();
    assert_eq!(player.stream_count(), 0);
    assert!(player.is_initialized());

    player.deinit();
    assert!(!player.is_initialized());
    assert!(matches!(
        player.open(&source, "Intro"),
        Err(VideoError::NotInitialized)
    ));
}

#[test]
fn volume_is_clamped() {
    let mut player = VideoPlayer::new();
    player.set_volume(2.0);
    assert_eq!(player.volume(), 1.0);
    player.set_volume(-1.0);
    assert_eq!(player.volume(), 0.0);
}
