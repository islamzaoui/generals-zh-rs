//! Bounded IMA-ADPCM WAV decoding to interleaved PCM samples.
//!
//! Ported from: `Core/GameEngineDevice/Source/MilesAudioDevice/MilesAudioManager.cpp`
//! (`loadFileForRead`: `WAVE_FORMAT_IMA_ADPCM` files are decompressed with
//! `AIL_decompress_ADPCM` into the sample cache before playback; stereo positional sounds
//! are rejected at that play-level call site, while 2-D stereo decompresses normally).
//!
//! `kira` 0.10 decodes WAV through symphonia's PCM codec only, so retail IMA-ADPCM sound
//! effects fail there. This module is the fallback for the static-sound path: it parses the
//! RIFF/fmt/data chunks with bounds checks on every read, decodes each block (per-channel
//! predictor + step index, standard IMA step table) to i16 PCM, and reports malformed input
//! as `Err` instead of panicking. The upstream positional-stereo rejection is a play-level
//! rule in Miles; decoding here accepts mono and stereo alike, as `AIL_decompress_ADPCM`
//! does, and leaves placement policy to the manager.

/// WAVE format tag for IMA-ADPCM (`WAVE_FORMAT_IMA_ADPCM`).
const FORMAT_IMA_ADPCM: u16 = 0x11;

/// Standard IMA-ADPCM step table (89 entries).
const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60,
    66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371,
    408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878,
    2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845,
    8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086,
    29794, 32767,
];

/// Step-index adjustment per nibble magnitude (`nibble & 7`).
const INDEX_TABLE: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// Decoded PCM: interleaved i16 samples plus their format.
pub(crate) struct DecodedPcm {
    /// Interleaved samples (`samples.len() / channels` per channel).
    pub(crate) samples: Vec<i16>,
    /// Sample rate in Hz.
    pub(crate) sample_rate: u32,
    /// Channel count (1 or 2).
    pub(crate) channels: u16,
}

/// The `fmt ` fields this decoder needs.
struct Fmt {
    audio_format: u16,
    channels: u16,
    sample_rate: u32,
    block_align: u16,
    bits_per_sample: u16,
}

/// Whether `bytes` is a WAV whose `fmt ` chunk declares IMA-ADPCM (format `0x11`).
pub(crate) fn is_ima_adpcm(bytes: &[u8]) -> bool {
    parse_header(bytes).is_ok_and(|header| header.fmt.audio_format == FORMAT_IMA_ADPCM)
}

/// Decodes an IMA-ADPCM WAV to interleaved PCM. Every malformed input — truncated chunks,
/// bad sizes, unsupported channel counts — is an `Err`, never a panic.
pub(crate) fn decode_ima_adpcm(bytes: &[u8]) -> Result<DecodedPcm, String> {
    let header = parse_header(bytes)?;
    let fmt = &header.fmt;
    if fmt.audio_format != FORMAT_IMA_ADPCM {
        return Err(format!("not IMA-ADPCM (format {:#x})", fmt.audio_format));
    }
    if fmt.bits_per_sample != 4 {
        return Err(format!("IMA-ADPCM bits {} (expected 4)", fmt.bits_per_sample));
    }
    if fmt.sample_rate == 0 {
        return Err("IMA-ADPCM sample rate 0".to_owned());
    }
    let channels = usize::from(fmt.channels);
    let block_align = usize::from(fmt.block_align);
    let header_bytes = 4 * channels;
    if block_align < header_bytes {
        return Err(format!("IMA-ADPCM block_align {block_align} below header {header_bytes}"));
    }
    let nibble_bytes = block_align - header_bytes;
    let total_nibbles = nibble_bytes * 2;
    if total_nibbles % channels != 0 {
        return Err("IMA-ADPCM block nibbles not divisible by channels".to_owned());
    }

    let data = header
        .data
        .ok_or_else(|| "IMA-ADPCM WAV has no data chunk".to_owned())?;
    let mut samples: Vec<i16> = Vec::new();
    let mut offset = data.start;
    while offset < data.end {
        let block_end = (offset + block_align).min(data.end);
        let block = bytes
            .get(offset..block_end)
            .ok_or_else(|| "IMA-ADPCM block out of bounds".to_owned())?;
        decode_block(block, channels, &mut samples)?;
        offset += block_align;
    }
    if let Some(total) = header.fact_samples {
        let wanted = total.saturating_mul(channels);
        samples.truncate(wanted);
    }
    Ok(DecodedPcm {
        samples,
        sample_rate: fmt.sample_rate,
        channels: fmt.channels,
    })
}

/// Decodes one ADPCM block: per-channel 4-byte headers (predictor, step index), then
/// nibble-interleaved samples (low nibble first, channels cycling).
fn decode_block(block: &[u8], channels: usize, out: &mut Vec<i16>) -> Result<(), String> {
    let header_bytes = 4 * channels;
    if block.len() < header_bytes {
        return Err("IMA-ADPCM block shorter than its headers".to_owned());
    }
    let mut predictor: Vec<i32> = Vec::with_capacity(channels);
    let mut index: Vec<i32> = Vec::with_capacity(channels);
    for channel in 0..channels {
        let at = channel * 4;
        let first = i16::from_le_bytes([block[at], block[at + 1]]);
        predictor.push(i32::from(first));
        index.push(i32::from(block[at + 2]).min(88));
        out.push(first);
    }
    let nibble_data = &block[header_bytes..];
    let available_nibbles = nibble_data.len() * 2;
    for nibble_at in 0..available_nibbles {
        let byte = nibble_data[nibble_at / 2];
        let nibble = if nibble_at % 2 == 0 { byte & 0x0F } else { byte >> 4 };
        let channel = nibble_at % channels;
        // The index is clamped to `0..=88` on every update (and from the header byte), so
        // the conversion cannot fail or go negative.
        let step_index = usize::try_from(index[channel]).unwrap_or(0);
        let step = STEP_TABLE[step_index.min(88)];
        let mut diff = step >> 3;
        if nibble & 4 != 0 {
            diff += step;
        }
        if nibble & 2 != 0 {
            diff += step >> 1;
        }
        if nibble & 1 != 0 {
            diff += step >> 2;
        }
        if nibble & 8 != 0 {
            diff = -diff;
        }
        let predicted = (predictor[channel] + diff).clamp(-32768, 32767);
        predictor[channel] = predicted;
        index[channel] = (index[channel] + INDEX_TABLE[(nibble & 7) as usize]).clamp(0, 88);
        out.push(i16::try_from(predicted).unwrap_or_default());
    }
    Ok(())
}

/// A located chunk body range inside the input.
struct Range {
    start: usize,
    end: usize,
}

/// Parsed WAV header pieces.
struct Header {
    fmt: Fmt,
    data: Option<Range>,
    fact_samples: Option<usize>,
}

/// Parses RIFF chunks up to `fmt `/`fact`/`data`; bounds-checked throughout.
fn parse_header(bytes: &[u8]) -> Result<Header, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a WAV file".to_owned());
    }
    let mut fmt: Option<Fmt> = None;
    let mut data: Option<Range> = None;
    let mut fact_samples: Option<usize> = None;
    let mut offset = 12usize;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = read_u32(bytes, offset + 4) as usize;
        let body_start = offset + 8;
        let body_end = body_start
            .checked_add(size)
            .filter(|end| *end <= bytes.len())
            .ok_or_else(|| "WAV chunk extends past end of file".to_owned())?;
        match id {
            b"fmt " => {
                if size < 16 {
                    return Err("WAV fmt chunk too small".to_owned());
                }
                fmt = Some(Fmt {
                    audio_format: read_u16(bytes, body_start),
                    channels: read_u16(bytes, body_start + 2),
                    sample_rate: read_u32(bytes, body_start + 4),
                    block_align: read_u16(bytes, body_start + 12),
                    bits_per_sample: read_u16(bytes, body_start + 14),
                });
            }
            b"data" => data = Some(Range {
                start: body_start,
                end: body_end,
            }),
            b"fact" if size >= 4 => {
                fact_samples = Some(read_u32(bytes, body_start) as usize);
            }
            _ => {}
        }
        offset = body_end + (size % 2);
    }
    let fmt = fmt.ok_or_else(|| "WAV has no fmt chunk".to_owned())?;
    if fmt.channels == 0 || fmt.channels > 2 {
        return Err(format!("unsupported WAV channel count {}", fmt.channels));
    }
    Ok(Header {
        fmt,
        data,
        fact_samples,
    })
}

fn read_u16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encodes per-channel frame lists into IMA-ADPCM blocks (greedy nibble choice,
    /// mirroring the decoder's predictor/step update), the inverse of `decode_block`.
    fn encode_blocks(channels: &[Vec<i16>], block_align: usize) -> Vec<u8> {
        let channels_count = channels.len();
        let header_bytes = 4 * channels_count;
        let nibbles_per_block = (block_align - header_bytes) * 2;
        let frames_per_block = nibbles_per_block / channels_count + 1;
        let total_frames = channels[0].len();
        let mut out = Vec::new();
        let mut done = 0;
        while done < total_frames {
            let take = (total_frames - done).min(frames_per_block);
            let mut predictor: Vec<i32> = Vec::new();
            let mut index: Vec<i32> = Vec::new();
            for frames in channels {
                let first = frames[done];
                out.extend_from_slice(&first.to_le_bytes());
                out.extend_from_slice(&[0, 0]);
                predictor.push(i32::from(first));
                index.push(0);
            }
            let mut nibbles: Vec<u8> = Vec::new();
            for frame in 1..take {
                for ((predicted_ch, index_ch), frames_all) in
                    predictor.iter_mut().zip(index.iter_mut()).zip(channels.iter())
                {
                    let target = i32::from(frames_all[done + frame]);
                    let step = STEP_TABLE[usize::try_from(*index_ch).unwrap_or(0).min(88)];
                    let mut best = (0u8, i32::MAX, 0i32, 0i32);
                    for nibble in 0..16u8 {
                        let mut diff = step >> 3;
                        if nibble & 4 != 0 {
                            diff += step;
                        }
                        if nibble & 2 != 0 {
                            diff += step >> 1;
                        }
                        if nibble & 1 != 0 {
                            diff += step >> 2;
                        }
                        if nibble & 8 != 0 {
                            diff = -diff;
                        }
                        let predicted = (*predicted_ch + diff).clamp(-32768, 32767);
                        let error = (predicted - target).abs();
                        if error < best.1 {
                            let next_index =
                                (*index_ch + INDEX_TABLE[(nibble & 7) as usize]).clamp(0, 88);
                            best = (nibble, error, predicted, next_index);
                        }
                    }
                    nibbles.push(best.0);
                    *predicted_ch = best.2;
                    *index_ch = best.3;
                }
            }
            while nibbles.len() < nibbles_per_block {
                nibbles.push(0);
            }
            for pair in nibbles.chunks(2) {
                let low = pair[0];
                let high = pair.get(1).copied().unwrap_or(0);
                out.push(low | (high << 4));
            }
            done += take;
        }
        out
    }

    /// Wraps encoded blocks in a WAV container with a `fact` sample count.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap
    )]
    fn wav_ima(channels: &[Vec<i16>], sample_rate: u32, block_align: usize) -> Vec<u8> {
        let data = encode_blocks(channels, block_align);
        let frames = channels[0].len();
        let mut bytes = Vec::new();
        let fmt_len = 16u32;
        let riff_len = 4 + (8 + fmt_len) + (8 + 4) + (8 + data.len() as u32);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&riff_len.to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&fmt_len.to_le_bytes());
        bytes.extend_from_slice(&FORMAT_IMA_ADPCM.to_le_bytes());
        bytes.extend_from_slice(&(channels.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * (block_align as u32) / 505).to_le_bytes());
        bytes.extend_from_slice(&(block_align as u16).to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(b"fact");
        bytes.extend_from_slice(&4u32.to_le_bytes());
        bytes.extend_from_slice(&(frames as u32).to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&data);
        bytes
    }

    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    fn sine(frames: usize, amplitude: f32, phase: f32) -> Vec<i16> {
        (0..frames)
            .map(|i| ((i as f32) * 0.03 + phase).sin() * amplitude)
            .map(|value| value as i16)
            .collect()
    }

    #[test]
    fn mono_adpcm_round_trips_a_known_signal() {
        let original = sine(505, 10_000.0, 0.0);
        let bytes = wav_ima(std::slice::from_ref(&original), 8000, 256);
        assert!(is_ima_adpcm(&bytes));

        let decoded = decode_ima_adpcm(&bytes).expect("valid ADPCM decodes");
        assert_eq!(decoded.sample_rate, 8000);
        assert_eq!(decoded.channels, 1);
        assert_eq!(decoded.samples.len(), 505);
        let errors: Vec<i32> = decoded
            .samples
            .iter()
            .zip(&original)
            .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
            .collect();
        let max_error = errors.iter().copied().max().unwrap_or(0);
        let mean_error = errors.iter().sum::<i32>()
            / i32::try_from(errors.len().max(1)).unwrap_or(1);
        // IMA quantization at a fresh block's step ramp-up is coarse for the first few
        // samples; the steady-state tracking must stay tight.
        assert!(mean_error <= 250, "mean IMA error {mean_error} exceeds tolerance");
        assert!(max_error <= 2500, "max IMA error {max_error} exceeds tolerance");

        // The mixer's fallback path turns the same file into static sound data.
        let data = crate::mixer::decode_static(&bytes).expect("decode_static falls back to ADPCM");
        assert_eq!(data.num_frames(), 505);
        assert!((data.duration().as_secs_f64() * 1000.0 - 63.125).abs() < 0.01);
    }

    #[test]
    fn stereo_adpcm_round_trips_both_channels() {
        let left = sine(249, 8000.0, 0.0);
        let right = sine(249, 8000.0, 1.0);
        let bytes = wav_ima(&[left.clone(), right.clone()], 11025, 256);

        let decoded = decode_ima_adpcm(&bytes).expect("valid stereo ADPCM decodes");
        assert_eq!(decoded.channels, 2);
        assert_eq!(decoded.samples.len(), 498);
        for (frame, (want_l, want_r)) in left.iter().zip(&right).enumerate() {
            let got_l = decoded.samples[frame * 2];
            let got_r = decoded.samples[frame * 2 + 1];
            let tolerance = if frame < 8 { 3000 } else { 1500 };
            assert!((i32::from(got_l) - i32::from(*want_l)).abs() <= tolerance, "left frame {frame}");
            assert!((i32::from(got_r) - i32::from(*want_r)).abs() <= tolerance, "right frame {frame}");
        }
    }

    #[test]
    fn corrupt_adpcm_inputs_error_instead_of_panicking() {
        let bytes = wav_ima(&[sine(505, 10_000.0, 0.0)], 8000, 256);

        let truncated = &bytes[..bytes.len() / 2];
        assert!(decode_ima_adpcm(truncated).is_err(), "truncated data chunk");
        assert!(crate::mixer::decode_static(truncated).is_err());

        assert!(decode_ima_adpcm(b"RIFFxxxxWAVE").is_err(), "no chunks");
        assert!(decode_ima_adpcm(b"not a wav file at all").is_err(), "bad magic");
        assert!(decode_ima_adpcm(&[]).is_err(), "empty input");

        // PCM format tag is not IMA-ADPCM.
        let mut pcm = bytes.clone();
        pcm[20] = 1;
        assert!(!is_ima_adpcm(&pcm));
        assert!(decode_ima_adpcm(&pcm).is_err());

        // Absurd channel count / block alignment.
        let mut bad_channels = bytes.clone();
        bad_channels[22] = 9;
        assert!(decode_ima_adpcm(&bad_channels).is_err());
        let mut bad_align = bytes.clone();
        bad_align[32] = 2;
        bad_align[33] = 0;
        assert!(decode_ima_adpcm(&bad_align).is_err());
    }
}
