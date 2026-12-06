//! CPU BC1/BC2/BC3 (DXT1/DXT3/DXT5) block decompression.
//!
//! Ported from: external/generals-game-code/Core/Libraries/Source/WWVegas/WW3D2/ww3dformat.cpp
//! (RGB565 endpoint expansion) and the DXT block layouts consumed by
//! `GeneralsMD/Code/Libraries/Source/WWVegas/WW3D2/ddsfile.cpp` at the pinned
//! revision. DXT2/DXT4 are the premultiplied-alpha variants of BC2/BC3:
//! same block layout, colors stored premultiplied by alpha.

#![allow(clippy::cast_possible_truncation, clippy::needless_range_loop)]

use super::format::{TextureError, TextureFormat};

fn expand5(value: u16) -> u8 {
    let value = value & 0x1f;
    ((value << 3) | (value >> 2)) as u8
}
fn expand6(value: u16) -> u8 {
    let value = value & 0x3f;
    ((value << 2) | (value >> 4)) as u8
}
fn rgb565(packed: u16) -> [u8; 3] {
    [
        expand5(packed >> 11),
        expand6(packed >> 5),
        expand5(packed),
    ]
}
fn color_bytes(block: &[u8], offset: usize) -> (u16, u16, u32) {
    let c0 = u16::from_le_bytes([block[offset], block[offset + 1]]);
    let c1 = u16::from_le_bytes([block[offset + 2], block[offset + 3]]);
    let bits = u32::from_le_bytes([
        block[offset + 4],
        block[offset + 5],
        block[offset + 6],
        block[offset + 7],
    ]);
    (c0, c1, bits)
}
fn bc1_palette(c0: u16, c1: u16) -> [[u8; 4]; 4] {
    let a = rgb565(c0);
    let b = rgb565(c1);
    if c0 > c1 {
        [
            [a[0], a[1], a[2], 255],
            [b[0], b[1], b[2], 255],
            [
                ((2 * u16::from(a[0]) + u16::from(b[0])) / 3) as u8,
                ((2 * u16::from(a[1]) + u16::from(b[1])) / 3) as u8,
                ((2 * u16::from(a[2]) + u16::from(b[2])) / 3) as u8,
                255,
            ],
            [
                ((u16::from(a[0]) + 2 * u16::from(b[0])) / 3) as u8,
                ((u16::from(a[1]) + 2 * u16::from(b[1])) / 3) as u8,
                ((u16::from(a[2]) + 2 * u16::from(b[2])) / 3) as u8,
                255,
            ],
        ]
    } else {
        [
            [a[0], a[1], a[2], 255],
            [b[0], b[1], b[2], 255],
            [
                u16::midpoint(u16::from(a[0]), u16::from(b[0])) as u8,
                u16::midpoint(u16::from(a[1]), u16::from(b[1])) as u8,
                u16::midpoint(u16::from(a[2]), u16::from(b[2])) as u8,
                255,
            ],
            [0, 0, 0, 0],
        ]
    }
}
fn bc_color_palette(c0: u16, c1: u16) -> [[u8; 4]; 4] {
    // BC2/BC3 color blocks always use the four-color interpolation.
    let mut palette = bc1_palette(c0.max(c1), c1.min(c0));
    for entry in &mut palette {
        entry[3] = 255;
    }
    palette
}
fn unpremultiply(pixel: [u8; 4]) -> [u8; 4] {
    let alpha = u16::from(pixel[3]);
    if alpha == 0 {
        return [0, 0, 0, 0];
    }
    let channel = |value: u8| {
        ((u32::from(value) * 255 + u32::from(pixel[3]) / 2) / u32::from(pixel[3])).min(255) as u8
    };
    [channel(pixel[0]), channel(pixel[1]), channel(pixel[2]), pixel[3]]
}
fn bc3_alpha(block: &[u8]) -> [u8; 16] {
    let a0 = u16::from(block[0]);
    let a1 = u16::from(block[1]);
    let mut table = [0u8; 8];
    table[0] = a0 as u8;
    table[1] = a1 as u8;
    if a0 > a1 {
        for i in 0..6u16 {
            table[(i + 2) as usize] = (((6 - i) * a0 + (i + 1) * a1) / 7) as u8;
        }
    } else {
        for i in 0..4u16 {
            table[(i + 2) as usize] = (((4 - i) * a0 + (i + 1) * a1) / 5) as u8;
        }
        table[6] = 0;
        table[7] = 255;
    }
    let mut indices = [0u8; 16];
    for texel in 0..16 {
        let bit = texel * 3;
        let byte = bit / 8;
        let shift = bit % 8;
        let mut value = u32::from(block[2 + byte]);
        if byte + 1 < 8 {
            value |= u32::from(block[3 + byte]) << 8;
        }
        indices[texel] = table[((value >> shift) & 7) as usize];
    }
    indices
}
fn decode_block(format: TextureFormat, block: &[u8], premultiplied: bool) -> [[u8; 4]; 16] {
    let mut out = [[0u8; 4]; 16];
    match format {
        TextureFormat::Bc1 => {
            let (c0, c1, bits) = color_bytes(block, 0);
            let palette = bc1_palette(c0, c1);
            for texel in 0..16 {
                out[texel] = palette[((bits >> (2 * texel)) & 3) as usize];
            }
        }
        TextureFormat::Bc2 => {
            let (c0, c1, bits) = color_bytes(block, 8);
            let palette = bc_color_palette(c0, c1);
            for texel in 0..16 {
                let byte = block[texel / 2];
                let alpha = if texel % 2 == 0 { byte & 0x0f } else { byte >> 4 };
                let mut pixel = palette[((bits >> (2 * texel)) & 3) as usize];
                pixel[3] = alpha * 17;
                out[texel] = pixel;
            }
        }
        TextureFormat::Bc3 => {
            let (c0, c1, bits) = color_bytes(block, 8);
            let palette = bc_color_palette(c0, c1);
            let alphas = bc3_alpha(block);
            for texel in 0..16 {
                let mut pixel = palette[((bits >> (2 * texel)) & 3) as usize];
                pixel[3] = alphas[texel];
                out[texel] = pixel;
            }
        }
        TextureFormat::Rgba8 => unreachable!("BC decompression of uncompressed format"),
    }
    if premultiplied {
        for pixel in &mut out {
            *pixel = unpremultiply(*pixel);
        }
    }
    out
}

/// Decompresses one packed BC mip level to RGBA8 rows.
///
/// # Errors
/// Returns an error for non-BC formats, zero dimensions, or truncated blocks.
pub fn decompress_bc_mip(
    format: TextureFormat,
    width: u32,
    height: u32,
    data: &[u8],
    premultiplied: bool,
) -> Result<Vec<u8>, TextureError> {
    if !format.is_compressed() || width == 0 || height == 0 {
        return Err(TextureError::InvalidDimensions { width, height });
    }
    let blocks_x = width.div_ceil(4) as usize;
    let blocks_y = height.div_ceil(4) as usize;
    let block_bytes = format.bytes_per_block();
    let expected = blocks_x * blocks_y * block_bytes;
    if data.len() < expected {
        return Err(TextureError::InvalidDataLength {
            expected,
            actual: data.len(),
        });
    }
    let mut out = vec![0u8; (width as usize) * (height as usize) * 4];
    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            let offset = (by * blocks_x + bx) * block_bytes;
            let block = decode_block(format, &data[offset..offset + block_bytes], premultiplied);
            for ty in 0..4 {
                for tx in 0..4 {
                    let x = bx * 4 + tx;
                    let y = by * 4 + ty;
                    if x < width as usize && y < height as usize {
                        let target = (y * width as usize + x) * 4;
                        out[target..target + 4].copy_from_slice(&block[ty * 4 + tx]);
                    }
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block_bc1(c0: u16, c1: u16, indices: u32) -> Vec<u8> {
        let mut block = Vec::new();
        block.extend_from_slice(&c0.to_le_bytes());
        block.extend_from_slice(&c1.to_le_bytes());
        block.extend_from_slice(&indices.to_le_bytes());
        block
    }

    #[test]
    fn bc1_solid_and_transparent_blocks_decode() {
        // c0 = red (565), c1 = black, all indices 0.
        let data = decompress_bc_mip(TextureFormat::Bc1, 4, 4, &block_bc1(0xf800, 0, 0), false)
            .unwrap();
        assert!(data.chunks_exact(4).all(|p| p == [255, 0, 0, 255]));
        // c0 < c1: index 3 is transparent black.
        let data =
            decompress_bc_mip(TextureFormat::Bc1, 4, 4, &block_bc1(0, 0xffff, u32::MAX), false).unwrap();
        assert!(data.chunks_exact(4).all(|p| p == [0, 0, 0, 0]));
        assert!(decompress_bc_mip(TextureFormat::Bc1, 4, 4, &[0; 4], false).is_err());
    }

    #[test]
    fn bc2_explicit_alpha_nibbles_decode() {
        let mut block = vec![0x88u8; 8];
        block.extend_from_slice(&block_bc1(0xf800, 0, 0));
        let data = decompress_bc_mip(TextureFormat::Bc2, 4, 4, &block, false).unwrap();
        assert!(data.chunks_exact(4).all(|p| p == [255, 0, 0, 136]));
    }

    #[test]
    fn bc3_alpha_block_and_premultiplied_unpremultiply() {
        // a0=170, a1=85, indices 0 -> alpha 170; color index0 = 0x5200ish gray.
        let mut block = vec![170u8, 85];
        block.extend_from_slice(&[0; 6]);
        // c0 rgb565 gray ~ (82, 65, 0)? use solid via indices 0 with c0=0xFFFF.
        block.extend_from_slice(&block_bc1(0xffff, 0, 0));
        let data = decompress_bc_mip(TextureFormat::Bc3, 4, 4, &block, false).unwrap();
        assert!(data.chunks_exact(4).all(|p| p == [255, 255, 255, 170]));
        // Premultiplied: rgb stored at 170-alpha scale: 100*170/255=67 -> back to ~100.
        let mut block = vec![170u8, 0];
        block.extend_from_slice(&[0; 6]);
        // c0 with r5=12 -> expanded 99 (premultiplied value 67 approx via 565 rounding)
        block.extend_from_slice(&block_bc1(12 << 11, 0, 0));
        let plain = decompress_bc_mip(TextureFormat::Bc3, 4, 4, &block, false).unwrap();
        let premult = decompress_bc_mip(TextureFormat::Bc3, 4, 4, &block, true).unwrap();
        assert_eq!(plain[0], 99);
        assert!((i32::from(premult[0]) - 148).abs() <= 2, "{}", premult[0]);
        assert_eq!(premult[3], 170);
    }
}
