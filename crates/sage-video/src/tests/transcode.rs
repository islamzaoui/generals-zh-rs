//! `SAGEVID` encoder tests: round-trip through the parser and the Bink fixture.

use crate::{BinkVideoStream, PixelFormat, SageClip, VideoBuffer, VideoStream};

#[test]
fn encoded_clip_round_trips_through_the_parser() {
    let frames = vec![
        vec![255, 0, 0, 255, 0, 255, 0, 255],
        vec![0, 0, 255, 255, 9, 8, 7, 255],
    ];
    let encoded = SageClip::encode(2, 1, 24, 1, &frames).unwrap();
    let clip = SageClip::parse(&encoded).unwrap();
    assert_eq!(clip.header.width, 2);
    assert_eq!(clip.header.height, 1);
    assert_eq!(clip.header.frame_count, 2);
    assert_eq!(clip.frames, frames);
}

#[test]
fn encoding_rejects_unusable_input() {
    assert!(SageClip::encode(0, 1, 30, 1, &[vec![0; 4]]).is_err());
    assert!(SageClip::encode(1, 1, 0, 1, &[vec![0; 4]]).is_err());
    assert!(SageClip::encode(1, 1, 30, 1, &[]).is_err());
    assert!(SageClip::encode(2, 2, 30, 1, &[vec![0; 4]]).is_err());
}

#[test]
fn bink_fixture_transcodes_to_sagevid() {
    // The same loop the sagevid-encode bin runs.
    let mut stream = BinkVideoStream::from_bytes("fixture", super::SYNTHETIC_BIK.to_vec()).unwrap();
    let (width, height) = (stream.width(), stream.height());
    let mut buffer = VideoBuffer::new(PixelFormat::X8R8G8B8, width, height).unwrap();
    let mut frames = Vec::new();
    for _ in 0..stream.frame_count() {
        stream.frame_decompress().unwrap();
        stream.frame_render(&mut buffer).unwrap();
        frames.push(buffer.bytes().to_vec());
        stream.frame_next();
    }
    let encoded = SageClip::encode(width, height, 10, 1, &frames).unwrap();
    let clip = SageClip::parse(&encoded).unwrap();
    assert_eq!(clip.frames.len(), 3);
    assert_eq!(clip.frames[2][0..4], [128, 128, 128, 255]);
}
