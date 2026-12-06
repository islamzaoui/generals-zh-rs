//! Typed W3D asset decoder fixtures.

use super::*;
use crate::W3dChunkHeader;

fn leaf(kind: u32, data: Vec<u8>) -> W3dChunk {
    W3dChunk {
        header: W3dChunkHeader {
            chunk_type: kind,
            chunk_size: u32::try_from(data.len()).expect("test chunk fits in u32"),
        },
        children: vec![],
        data,
    }
}
fn container(kind: u32, children: Vec<W3dChunk>) -> W3dChunk {
    W3dChunk {
        header: W3dChunkHeader {
            chunk_type: kind,
            chunk_size: 0x8000_0000,
        },
        children,
        data: vec![],
    }
}

mod animation;
mod legacy;
mod mesh;
mod objects;
mod sphere_ring;
