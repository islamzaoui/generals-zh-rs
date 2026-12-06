//! Ported from: `Core/Libraries/Source/WWVegas/WW3D2/hmorphanim.cpp` and
//! `w3d_file.h` (`W3dMorphAnimHeaderStruct`, `W3dMorphAnimKeyStruct`).
//! W3D morph animation decoder.

use crate::{W3dChunk, W3dError};

use super::super::{
    W3dMorphAnimation, W3dMorphChannel, W3dMorphKey,
    common::{child, ensure, f32_at, invalid_array, name, optional_child, u32_at},
};

/// Decodes a morph animation (`HMorphAnimClass::Load_W3D`): header, then
/// channel wrappers (pose-name string + morph-key records), then the
/// per-pivot channel index array. Pose animations themselves are resolved
/// by name upstream and are not embedded in this chunk.
pub(in crate::assets) fn decode_morph_animation(
    root: &W3dChunk,
) -> Result<W3dMorphAnimation, W3dError> {
    let data = child(root, 0x2c1)?;
    ensure(data, 48, 0x2c0, 0x2c1)?;
    let mut channels = Vec::new();
    for channel in root
        .children
        .iter()
        .filter(|chunk| chunk.header.chunk_type == 0x2c2)
    {
        let pose_name = optional_child(channel, 0x2c3).map_or_else(String::new, name);
        let mut keys = Vec::new();
        if let Some(key_data) = optional_child(channel, 0x2c4) {
            if key_data.len() % 8 != 0 {
                return Err(invalid_array(0x2c2, 0x2c4, 8, key_data.len()));
            }
            for record in key_data.chunks_exact(8) {
                keys.push(W3dMorphKey {
                    morph_frame: u32_at(record, 0),
                    pose_frame: u32_at(record, 4),
                });
            }
        }
        channels.push(W3dMorphChannel { pose_name, keys });
    }
    let pivot_channels = match optional_child(root, 0x2c5) {
        Some(bytes) => {
            if bytes.len() % 4 != 0 {
                return Err(invalid_array(0x2c0, 0x2c5, 4, bytes.len()));
            }
            bytes
                .chunks_exact(4)
                .map(|entry| u32_at(entry, 0))
                .collect()
        }
        None => Vec::new(),
    };
    Ok(W3dMorphAnimation {
        version: u32_at(data, 0),
        name: name(&data[4..20]),
        hierarchy_name: name(&data[20..36]),
        frame_count: u32_at(data, 36),
        frame_rate: f32_at(data, 40),
        channel_count: u32_at(data, 44),
        channels,
        pivot_channels,
        chunks: root.children.clone(),
    })
}
