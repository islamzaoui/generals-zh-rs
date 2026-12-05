//! TGA image decoding.
//!
//! Supports uncompressed and RLE-compressed 8/16-bit grayscale and 16/24/32-bit
//! true-color images, including right-origin and top-origin image descriptors.

use super::format::{TextureError, TextureImage, pixel_bytes};

/// Pixel encoding shared by every pixel of an encoded TGA image.
#[derive(Debug, Clone, Copy)]
struct TgaPixelFormat {
    grayscale: bool,
    depth: u8,
    alpha_bits: u8,
    bytes_per_pixel: usize,
}

fn decode_tga_pixel(pixel: &[u8], format: TgaPixelFormat) -> [u8; 4] {
    match (format.grayscale, format.depth) {
        (true, 8) => [pixel[0], pixel[0], pixel[0], 255],
        (true, 16) => [pixel[0], pixel[0], pixel[0], pixel[1]],
        (false, 16) => {
            let packed = u16::from_le_bytes([pixel[0], pixel[1]]);
            let expand5 = |value: u16| {
                // Five-bit channels expand to at most 255.
                u8::try_from((value << 3) | (value >> 2))
                    .expect("five-bit channel expands to a byte")
            };
            let alpha = if format.alpha_bits == 0 || packed & 0x8000 != 0 {
                255
            } else {
                0
            };
            [
                expand5((packed >> 10) & 0x1f),
                expand5((packed >> 5) & 0x1f),
                expand5(packed & 0x1f),
                alpha,
            ]
        }
        (false, 24) => [pixel[2], pixel[1], pixel[0], 255],
        (false, 32) => [pixel[2], pixel[1], pixel[0], pixel[3]],
        _ => unreachable!("TGA format was validated before pixel decoding"),
    }
}

/// Decodes uncompressed and RLE-compressed 8/16-bit grayscale and 16/24/32-bit true-color TGA.
///
/// # Errors
/// Returns an error when the header, dimensions, pixel encoding, or compressed
/// payload is invalid or unsupported.
pub fn decode_tga(bytes: &[u8]) -> Result<TextureImage, TextureError> {
    if bytes.len() < 18 {
        return Err(TextureError::InvalidHeader);
    }
    let id_length = usize::from(bytes[0]);
    let color_map_type = bytes[1];
    let image_type = bytes[2];
    let width = u32::from(u16::from_le_bytes([bytes[12], bytes[13]]));
    let height = u32::from(u16::from_le_bytes([bytes[14], bytes[15]]));
    let depth = bytes[16];
    let descriptor = bytes[17];
    if color_map_type != 0 {
        return Err(TextureError::UnsupportedEncoding("TGA color maps".into()));
    }
    let (grayscale, rle) = match image_type {
        2 => (false, false),
        3 => (true, false),
        10 => (false, true),
        11 => (true, true),
        _ => {
            return Err(TextureError::UnsupportedEncoding(format!(
                "TGA image type {image_type}"
            )));
        }
    };
    let bytes_per_pixel = match (grayscale, depth) {
        (true, 8) => 1,
        (_, 16) => 2,
        (false, 24) => 3,
        (false, 32) => 4,
        _ => {
            return Err(TextureError::UnsupportedEncoding(format!(
                "TGA {depth}-bit pixel encoding"
            )));
        }
    };
    let pixel_count = pixel_bytes(width, height, 1)?;
    let output_size = pixel_bytes(width, height, 4)?;
    let cursor = 18usize
        .checked_add(id_length)
        .ok_or(TextureError::InvalidHeader)?;
    if cursor > bytes.len() {
        return Err(TextureError::InvalidDataLength {
            expected: cursor,
            actual: bytes.len(),
        });
    }
    let format = TgaPixelFormat {
        grayscale,
        depth,
        alpha_bits: descriptor & 0x0f,
        bytes_per_pixel,
    };
    let decoded = decode_tga_pixels(bytes, cursor, rle, pixel_count, format)?;

    let mut rgba = vec![0; output_size];
    let width_usize = width as usize;
    let height_usize = height as usize;
    let right_origin = descriptor & 0x10 != 0;
    let top_origin = descriptor & 0x20 != 0;
    for (source_index, pixel) in decoded.into_iter().enumerate() {
        let sx = source_index % width_usize;
        let sy = source_index / width_usize;
        let x = if right_origin {
            width_usize - 1 - sx
        } else {
            sx
        };
        let y = if top_origin {
            sy
        } else {
            height_usize - 1 - sy
        };
        let target = (y * width_usize + x) * 4;
        rgba[target..target + 4].copy_from_slice(&pixel);
    }
    TextureImage::rgba8(width, height, rgba)
}

fn decode_tga_pixels(
    bytes: &[u8],
    mut cursor: usize,
    rle: bool,
    pixel_count: usize,
    format: TgaPixelFormat,
) -> Result<Vec<[u8; 4]>, TextureError> {
    let mut decoded = Vec::with_capacity(pixel_count);
    while decoded.len() < pixel_count {
        let packet_count = if rle {
            let header = *bytes.get(cursor).ok_or(TextureError::InvalidDataLength {
                expected: cursor + 1,
                actual: bytes.len(),
            })?;
            cursor += 1;
            usize::from(header & 0x7f) + 1
        } else {
            pixel_count - decoded.len()
        };
        if packet_count > pixel_count - decoded.len() {
            return Err(TextureError::InvalidHeader);
        }
        if rle && bytes[cursor - 1] & 0x80 != 0 {
            let end = cursor
                .checked_add(format.bytes_per_pixel)
                .ok_or(TextureError::InvalidHeader)?;
            let pixel = bytes
                .get(cursor..end)
                .ok_or(TextureError::InvalidDataLength {
                    expected: end,
                    actual: bytes.len(),
                })?;
            cursor = end;
            let rgba = decode_tga_pixel(pixel, format);
            decoded.extend(std::iter::repeat_n(rgba, packet_count));
        } else {
            let byte_count = packet_count
                .checked_mul(format.bytes_per_pixel)
                .ok_or(TextureError::InvalidHeader)?;
            let end = cursor
                .checked_add(byte_count)
                .ok_or(TextureError::InvalidHeader)?;
            let packet = bytes
                .get(cursor..end)
                .ok_or(TextureError::InvalidDataLength {
                    expected: end,
                    actual: bytes.len(),
                })?;
            cursor = end;
            for pixel in packet.chunks_exact(format.bytes_per_pixel) {
                decoded.push(decode_tga_pixel(pixel, format));
            }
        }
        if !rle {
            break;
        }
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::decode_tga;

    #[test]
    fn tga_decodes_bottom_left_bgr_pixels_to_top_left_rgba() {
        let mut tga = vec![0; 18];
        tga[2] = 2;
        tga[12..14].copy_from_slice(&1_u16.to_le_bytes());
        tga[14..16].copy_from_slice(&2_u16.to_le_bytes());
        tga[16] = 24;
        tga.extend_from_slice(&[255, 0, 0, 0, 0, 255]);
        let image = decode_tga(&tga).unwrap();
        assert_eq!(image.mips[0].data, [255, 0, 0, 255, 0, 0, 255, 255]);
    }
    #[test]
    fn tga_rle_grayscale_preserves_opaque_alpha_and_origin() {
        let mut tga = vec![0; 18];
        tga[2] = 11;
        tga[12..14].copy_from_slice(&2_u16.to_le_bytes());
        tga[14..16].copy_from_slice(&1_u16.to_le_bytes());
        tga[16] = 8;
        tga[17] = 0x20;
        tga.extend_from_slice(&[0x81, 64]);
        let image = decode_tga(&tga).unwrap();
        assert_eq!(image.mips[0].data, [64, 64, 64, 255, 64, 64, 64, 255]);
    }

    #[test]
    fn tga_truecolor_16_decodes_5551_alpha() {
        let mut tga = vec![0; 18];
        tga[2] = 2;
        tga[12..14].copy_from_slice(&1_u16.to_le_bytes());
        tga[14..16].copy_from_slice(&1_u16.to_le_bytes());
        tga[16] = 16;
        tga[17] = 1;
        tga.extend_from_slice(&0xfc00_u16.to_le_bytes());
        let image = decode_tga(&tga).unwrap();
        assert_eq!(image.mips[0].data, [255, 0, 0, 255]);
    }
}
