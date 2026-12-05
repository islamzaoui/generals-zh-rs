//! Tests for W3D mesh decoders.

use crate::W3dChunk;
use crate::W3dChunkHeader;

/// Helper to build a minimal in-memory chunk from a type id and data payload.
#[allow(dead_code)]
fn chunk(kind: u32, data: &[u8]) -> W3dChunk {
    W3dChunk {
        header: W3dChunkHeader {
            chunk_type: kind,
            chunk_size: u32::try_from(data.len()).expect("chunk size fits in u32"),
        },
        data: data.to_vec(),
        children: Vec::new(),
    }
}
