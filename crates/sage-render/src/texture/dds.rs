//! DDS (DXT1/DXT3/DXT5 and uncompressed) image decoding.
//!
//! BC blocks and mip levels are retained without lossy CPU decompression.

use super::format::{TextureError, TextureFormat, TextureImage, TextureMip, pixel_bytes};

fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, TextureError> {
    let b = bytes
        .get(offset..offset + 4)
        .ok_or(TextureError::InvalidHeader)?;
    Ok(u32::from_le_bytes(b.try_into().expect("four bytes")))
}

#[allow(clippy::cast_possible_truncation)]
fn mask_channel(pixel: u32, mask: u32, default: u8) -> u8 {
    if mask == 0 {
        return default;
    }
    let shift = mask.trailing_zeros();
    let max = mask >> shift;
    let value = (pixel & mask) >> shift;
    ((u64::from(value) * 255 + u64::from(max) / 2) / u64::from(max)) as u8
}

/// Decodes DDS DXT1/DXT2/DXT3/DXT4/DXT5 and uncompressed masked formats.
///
/// DXT2/DXT4 are premultiplied BC2/BC3: blocks are CPU-decompressed and
/// unpremultiplied to RGBA8. Uncompressed 8/16/24/32-bit formats (including
/// R5G6B5, A1R5G5B5, A4R4G4B4, A8R3G3B2, L8, A8, A8L8 when masks are present)
/// are expanded through their DDS channel masks.
///
/// # Errors
/// Returns an error for malformed headers, invalid dimensions, unsupported
/// encodings (DX10), or truncated data.
#[allow(clippy::too_many_lines)]
pub fn decode_dds(bytes: &[u8]) -> Result<TextureImage, TextureError> {
    if bytes.len() < 128 || &bytes[..4] != b"DDS " || u32_at(bytes, 4)? != 124 {
        return Err(TextureError::InvalidHeader);
    }
    let width = u32_at(bytes, 16)?;
    let height = u32_at(bytes, 12)?;
    let header_flags = u32_at(bytes, 8)?;
    let declared_pitch = u32_at(bytes, 20)? as usize;
    let mip_count = u32_at(bytes, 28)?.max(1);
    let flags = u32_at(bytes, 80)?;
    let fourcc = bytes.get(84..88).ok_or(TextureError::InvalidHeader)?;
    let bit_count = u32_at(bytes, 88)?;
    let masks = [
        u32_at(bytes, 92)?,
        u32_at(bytes, 96)?,
        u32_at(bytes, 100)?,
        u32_at(bytes, 104)?,
    ];
    let (mut format, premultiplied) = if flags & 4 != 0 {
        match fourcc {
            b"DXT1" => (TextureFormat::Bc1, false),
            b"DXT2" => (TextureFormat::Bc2, true),
            b"DXT3" => (TextureFormat::Bc2, false),
            b"DXT4" => (TextureFormat::Bc3, true),
            b"DXT5" => (TextureFormat::Bc3, false),
            b"DX10" => {
                return Err(TextureError::UnsupportedEncoding(
                    "DDS DX10 extension".into(),
                ));
            }
            _ => return Err(TextureError::UnsupportedEncoding("DDS FOURCC".into())),
        }
    } else if flags & 0x40 != 0 && matches!(bit_count, 8 | 16 | 24 | 32) {
        (TextureFormat::Rgba8, false)
    } else {
        return Err(TextureError::UnsupportedEncoding("DDS pixel format".into()));
    };
    let uncompressed_bpp = (bit_count as usize / 8).max(1);
    pixel_bytes(width, height, 1)?;
    let maximum_mip_count = u32::BITS - width.max(height).leading_zeros();
    if mip_count > maximum_mip_count {
        return Err(TextureError::InvalidHeader);
    }
    let mut mips = Vec::new();
    let mut offset = 128usize;
    let mut mw = width;
    let mut mh = height;
    for level in 0..mip_count {
        let packed_row_bytes = if format.is_compressed() {
            (mw as usize)
                .div_ceil(4)
                .checked_mul(format.bytes_per_block())
        } else {
            Some(
                (mw as usize)
                    .checked_mul(uncompressed_bpp)
                    .ok_or(TextureError::InvalidHeader)?,
            )
        }
        .ok_or(TextureError::InvalidHeader)?;
        let source_row_pitch =
            if format == TextureFormat::Rgba8 && level == 0 && header_flags & 0x8 != 0 {
                declared_pitch.max(packed_row_bytes)
            } else {
                packed_row_bytes
            };
        let row_count = if format.is_compressed() {
            (mh as usize).div_ceil(4)
        } else {
            mh as usize
        };
        let len = source_row_pitch
            .checked_mul(row_count)
            .ok_or(TextureError::InvalidHeader)?;
        let end = offset.checked_add(len).ok_or(TextureError::InvalidHeader)?;
        let src = bytes
            .get(offset..end)
            .ok_or(TextureError::InvalidDataLength {
                expected: end,
                actual: bytes.len(),
            })?;
        let data = if format == TextureFormat::Rgba8 {
            let mut rgba = Vec::with_capacity(pixel_bytes(mw, mh, 4)?);
            for row in src.chunks_exact(source_row_pitch).take(row_count) {
                for p in row[..packed_row_bytes].chunks_exact(uncompressed_bpp) {
                    let mut padded = [0u8; 4];
                    padded[..p.len()].copy_from_slice(p);
                    let px = u32::from_le_bytes(padded);
                    // L8/A8L8: a missing color channel falls back to the
                    // luminance mask; alpha-only falls back to white.
                    let lum = masks[..3]
                        .iter()
                        .find(|mask| **mask != 0)
                        .map_or(0, |&mask| mask_channel(px, mask, 0));
                    let channel = |index: usize| {
                        if masks[index] != 0 {
                            mask_channel(px, masks[index], 0)
                        } else if masks[..3].iter().all(|mask| *mask == 0) {
                            255
                        } else {
                            lum
                        }
                    };
                    rgba.extend_from_slice(&[
                        channel(0),
                        channel(1),
                        channel(2),
                        mask_channel(px, masks[3], 255),
                    ]);
                }
            }
            rgba
        } else {
            src.to_vec()
        };
        mips.push(TextureMip {
            width: mw,
            height: mh,
            data,
        });
        offset = end;
        mw = (mw / 2).max(1);
        mh = (mh / 2).max(1);
    }
    if premultiplied {
        // DXT2/DXT4 store premultiplied color; unpremultiply to RGBA8 so the
        // GPU BC2/BC3 (non-premultiplied) upload or CPU fallback is correct.
        for mip in &mut mips {
            mip.data = super::bc::decompress_bc_mip(format, mip.width, mip.height, &mip.data, true)?;
        }
        format = TextureFormat::Rgba8;
    }
    Ok(TextureImage { format, mips })
}

#[cfg(test)]
mod tests {
    use super::decode_dds;
    use crate::TextureFormat;

    #[test]
    fn dds_rejects_mip_levels_beyond_the_complete_chain() {
        let mut dds = vec![0; 144];
        dds[..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124_u32.to_le_bytes());
        dds[12..16].copy_from_slice(&1_u32.to_le_bytes());
        dds[16..20].copy_from_slice(&1_u32.to_le_bytes());
        dds[28..32].copy_from_slice(&2_u32.to_le_bytes());
        dds[80..84].copy_from_slice(&4_u32.to_le_bytes());
        dds[84..88].copy_from_slice(b"DXT1");

        assert_eq!(decode_dds(&dds), Err(crate::TextureError::InvalidHeader));
    }

    #[test]
    fn dds_retains_bc1_mips_without_decompression() {
        let mut dds = vec![0; 144];
        dds[..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124_u32.to_le_bytes());
        dds[12..16].copy_from_slice(&4_u32.to_le_bytes());
        dds[16..20].copy_from_slice(&4_u32.to_le_bytes());
        dds[28..32].copy_from_slice(&2_u32.to_le_bytes());
        dds[80..84].copy_from_slice(&4_u32.to_le_bytes());
        dds[84..88].copy_from_slice(b"DXT1");
        let image = decode_dds(&dds).unwrap();
        assert_eq!(image.format, TextureFormat::Bc1);
        assert_eq!(image.mips.len(), 2);
        assert_eq!(image.mips[0].data.len(), 8);
    }

    fn header(width: u32, height: u32, flags: u32, fourcc: &[u8; 4], bit_count: u32, masks: [u32; 4]) -> Vec<u8> {
        let mut dds = vec![0; 128];
        dds[..4].copy_from_slice(b"DDS ");
        dds[4..8].copy_from_slice(&124_u32.to_le_bytes());
        dds[12..16].copy_from_slice(&height.to_le_bytes());
        dds[16..20].copy_from_slice(&width.to_le_bytes());
        dds[28..32].copy_from_slice(&1_u32.to_le_bytes());
        dds[80..84].copy_from_slice(&flags.to_le_bytes());
        dds[84..88].copy_from_slice(fourcc);
        dds[88..92].copy_from_slice(&bit_count.to_le_bytes());
        for (index, mask) in masks.iter().enumerate() {
            dds[92 + index * 4..96 + index * 4].copy_from_slice(&mask.to_le_bytes());
        }
        dds
    }

    #[test]
    fn dds_uncompressed_565_and_24bit_expand_through_masks() {
        // 2x1 R5G6B5: red, green. Masks 0xF800/0x07E0/0x001F.
        let mut dds = header(2, 1, 0x40, b"\0\0\0\0", 16, [0xf800, 0x07e0, 0x001f, 0]);
        dds.extend_from_slice(&0xf800_u16.to_le_bytes());
        dds.extend_from_slice(&0x07e0_u16.to_le_bytes());
        let image = decode_dds(&dds).unwrap();
        assert_eq!(image.format, TextureFormat::Rgba8);
        assert_eq!(image.mips[0].data, [255, 0, 0, 255, 0, 255, 0, 255]);

        // 1x1 32-bit masked BGRA: LE bytes [10,20,30,40] -> RGBA [30,20,10,40].
        let mut dds = header(
            1,
            1,
            0x40,
            b"\0\0\0\0",
            32,
            [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000],
        );
        dds.extend_from_slice(&[10, 20, 30, 40]);
        let image = decode_dds(&dds).unwrap();
        assert_eq!(image.mips[0].data, [30, 20, 10, 40]);

        // 1x1 24-bit BGR-stored masks R=0xFF0000 G=0xFF00 B=0xFF, LE pixel blue.
        let mut dds = header(1, 1, 0x40, b"\0\0\0\0", 24, [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0]);
        dds.extend_from_slice(&[255, 0, 0]);
        let image = decode_dds(&dds).unwrap();
        assert_eq!(image.mips[0].data, [0, 0, 255, 255]);
    }

    #[test]
    fn dds_dxt2_premultiplied_decodes_to_unpremultiplied_rgba() {
        let mut dds = header(4, 4, 4, b"DXT2", 0, [0; 4]);
        // BC2 alpha nibbles all 8 -> alpha 136; color endpoint red index 0.
        dds.extend_from_slice(&[0x88u8; 8]);
        dds.extend_from_slice(&0xf800_u16.to_le_bytes());
        dds.extend_from_slice(&0_u16.to_le_bytes());
        dds.extend_from_slice(&0_u32.to_le_bytes());
        let image = decode_dds(&dds).unwrap();
        assert_eq!(image.format, TextureFormat::Rgba8);
        assert_eq!(image.mips[0].data.len(), 64);
        // Red 255 premultiplied at alpha 136 clamps back to 255.
        assert!(image.mips[0].data.chunks_exact(4).all(|p| p == [255, 0, 0, 136]));
    }
}
