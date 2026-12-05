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

/// Decodes DDS DXT1/DXT3/DXT5 and uncompressed 32-bit RGBA/BGRA images.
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
    let format = if flags & 4 != 0 {
        match fourcc {
            b"DXT1" => TextureFormat::Bc1,
            b"DXT3" => TextureFormat::Bc2,
            b"DXT5" => TextureFormat::Bc3,
            b"DX10" => {
                return Err(TextureError::UnsupportedEncoding(
                    "DDS DX10 extension".into(),
                ));
            }
            _ => return Err(TextureError::UnsupportedEncoding("DDS FOURCC".into())),
        }
    } else if flags & 0x40 != 0 && bit_count == 32 {
        TextureFormat::Rgba8
    } else {
        return Err(TextureError::UnsupportedEncoding("DDS pixel format".into()));
    };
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
                    .checked_mul(4)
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
                for p in row[..packed_row_bytes].chunks_exact(4) {
                    let px = p
                        .get(..4)
                        .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
                        .map_or(0, u32::from_le_bytes);
                    rgba.extend_from_slice(&[
                        mask_channel(px, masks[0], 0),
                        mask_channel(px, masks[1], 0),
                        mask_channel(px, masks[2], 0),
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
}
