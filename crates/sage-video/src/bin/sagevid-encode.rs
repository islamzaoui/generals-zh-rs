//! `sagevid-encode`: transcode a Bink movie (or raw RGBA frames) into a `SAGEVID` clip.
//!
//! The Bink input decodes through the same pure-Rust decoder the player uses
//! (`sage_video::BinkVideoStream`); raw mode reads tightly packed RGBA8 frames.
//! Audio is not carried into `SAGEVID` (the container is video-only).
//!
//! Usage:
//!   sagevid-encode <input.bik> <output.sagevid>
//!   sagevid-encode --raw <width>x<height> --fps <numerator>[/<denominator>] <input.rgba> <output.sagevid>

use std::process::ExitCode;

use sage_video::container::SageClip;
use sage_video::stream::VideoStream;
use sage_video::{BinkVideoStream, PixelFormat, VideoBuffer, VideoError};

fn main() -> ExitCode {
    match run() {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("sagevid-encode: {message}");
            ExitCode::FAILURE
        }
    }
}

struct Options {
    raw_size: Option<(u32, u32)>,
    fps: (u32, u32),
    input: String,
    output: String,
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut raw_size = None;
    let mut fps = (30, 1);
    let mut positional: Vec<String> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--raw" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--raw needs a <width>x<height> value")?;
                let (width, height) = value
                    .split_once('x')
                    .ok_or_else(|| format!("bad --raw size '{value}', want <width>x<height>"))?;
                raw_size = Some((
                    width.parse().map_err(|_| format!("bad width '{width}'"))?,
                    height
                        .parse()
                        .map_err(|_| format!("bad height '{height}'"))?,
                ));
            }
            "--fps" => {
                index += 1;
                let value = args.get(index).ok_or("--fps needs a value")?;
                fps = parse_fps(value)?;
            }
            other if other.starts_with('-') => return Err(format!("unknown option '{other}'")),
            other => positional.push(other.to_owned()),
        }
        index += 1;
    }
    if positional.len() != 2 {
        return Err(
            "usage: sagevid-encode [--raw WxH] [--fps N[/D]] <input> <output.sagevid>"
                .to_owned(),
        );
    }
    let [input, output] = positional.try_into().expect("two positional arguments");
    Ok(Options {
        raw_size,
        fps,
        input,
        output,
    })
}

fn parse_fps(value: &str) -> Result<(u32, u32), String> {
    match value.split_once('/') {
        Some((numerator, denominator)) => Ok((
            numerator
                .parse()
                .map_err(|_| format!("bad fps numerator '{numerator}'"))?,
            denominator
                .parse()
                .map_err(|_| format!("bad fps denominator '{denominator}'"))?,
        )),
        None => value
            .parse()
            .map(|numerator| (numerator, 1))
            .map_err(|_| format!("bad fps '{value}'")),
    }
}

fn run() -> Result<String, String> {
    let options = parse_options(&std::env::args().skip(1).collect::<Vec<_>>())?;
    let bytes = std::fs::read(&options.input)
        .map_err(|failure| format!("cannot read {}: {failure}", options.input))?;
    let bundle = match options.raw_size {
        Some((width, height)) => {
            let frame_bytes = (width * height * 4) as usize;
            if frame_bytes == 0 || bytes.len() % frame_bytes != 0 {
                return Err(format!(
                    "raw input of {} bytes is not a whole number of {width}x{height} RGBA frames",
                    bytes.len()
                ));
            }
            let frames = bytes.chunks(frame_bytes).map(<[u8]>::to_vec).collect();
            Transcoded {
                width,
                height,
                fps: options.fps,
                frames,
            }
        }
        None => transcode_bink(&bytes)?,
    };
    let Transcoded {
        width,
        height,
        fps,
        frames,
    } = bundle;
    let encoded = SageClip::encode(width, height, fps.0, fps.1, &frames)
        .map_err(|failure: VideoError| failure.to_string())?;
    std::fs::write(&options.output, &encoded)
        .map_err(|failure| format!("cannot write {}: {failure}", options.output))?;
    Ok(format!(
        "wrote {} ({} frames, {}x{}, {} bytes)",
        options.output,
        frames.len(),
        width,
        height,
        encoded.len()
    ))
}

/// A decoded movie ready to encode: dimensions, frame rate, and RGBA frames.
struct Transcoded {
    width: u32,
    height: u32,
    fps: (u32, u32),
    frames: Vec<Vec<u8>>,
}

fn transcode_bink(bytes: &[u8]) -> Result<Transcoded, String> {
    let mut stream = BinkVideoStream::from_bytes("sagevid-encode", bytes.to_vec())
        .map_err(|failure| failure.to_string())?;
    let (width, height) = (stream.width(), stream.height());
    let header = stream.header();
    let fps = (header.frame_rate_numerator, header.frame_rate_denominator);
    let mut buffer = VideoBuffer::new(PixelFormat::X8R8G8B8, width, height)
        .map_err(|failure| failure.to_string())?;
    let count = usize::try_from(stream.frame_count()).unwrap_or(0);
    let mut frames = Vec::with_capacity(count);
    for _ in 0..stream.frame_count() {
        stream
            .frame_decompress()
            .map_err(|failure| failure.to_string())?;
        stream
            .frame_render(&mut buffer)
            .map_err(|failure| failure.to_string())?;
        frames.push(buffer.bytes().to_vec());
        stream.frame_next();
    }
    Ok(Transcoded {
        width,
        height,
        fps,
        frames,
    })
}
