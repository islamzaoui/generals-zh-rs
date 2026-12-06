//! EA `BTree` decoder.
//!
//! Ported from `Core/Libraries/Source/Compression/EAC/btreedecode.cpp` at the
//! pinned revision. The stream carries a binary tree of byte pairs; leaves are
//! emitted directly, interior nodes are expanded recursively, and a "clue" byte
//! escapes into literal bytes or the end-of-stream marker.

use super::{CompressionError, Cursor, MAX_PREALLOCATION};

const CODEC: &str = "BTree";

/// Deepest tree expansion accepted. A valid tree has at most 256 nodes, so a
/// deeper walk can only come from a cyclic (corrupt) table.
const MAX_CHASE_DEPTH: usize = 256;

/// Decodes a `BTree` stream (the container header has already been removed).
pub(super) fn decode(stream: &[u8], expected: usize) -> Result<Vec<u8>, CompressionError> {
    let mut reader = Cursor::new(stream, CODEC);
    let packtype = reader.be(2)?;
    match packtype {
        0x46fb => {}
        0x47fb => reader.skip(3)?,
        _ => return Err(reader.corrupt("unknown BTree header type")),
    }
    let declared = reader.be(3)?;
    if declared != expected {
        return Err(reader.corrupt("header size disagrees with container size"));
    }

    let mut table = Table::new();
    let clue = reader.u8()?;
    table.cluetbl[usize::from(clue)] = Marker::Clue;
    let nodes = usize::from(reader.u8()?);
    for _ in 0..nodes {
        let node = reader.u8()?;
        let left = reader.u8()?;
        let right = reader.u8()?;
        let slot = usize::from(node);
        table.left[slot] = left;
        table.right[slot] = right;
        table.cluetbl[slot] = Marker::Interior;
    }

    let mut out = Vec::with_capacity(expected.min(MAX_PREALLOCATION));
    loop {
        let node = reader.u8()?;
        match table.cluetbl[usize::from(node)] {
            Marker::Leaf => push(&mut out, node, expected, &reader)?,
            Marker::Interior => table.chase(node, 0, &mut out, expected, &reader)?,
            Marker::Clue => {
                let next = reader.u8()?;
                if next == 0 {
                    break;
                }
                push(&mut out, next, expected, &reader)?;
            }
        }
    }

    if out.len() != expected {
        return Err(reader.corrupt("decoded length disagrees with header"));
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Marker {
    Leaf,
    Interior,
    Clue,
}

struct Table {
    cluetbl: [Marker; 256],
    left: [u8; 256],
    right: [u8; 256],
}

impl Table {
    fn new() -> Self {
        Self {
            cluetbl: [Marker::Leaf; 256],
            left: [0; 256],
            right: [0; 256],
        }
    }

    /// Emits the leaves under `node`. Any node with a marker other than
    /// `Leaf` is expanded, matching the upstream `BTREE_chase`.
    fn chase(
        &self,
        node: u8,
        depth: usize,
        out: &mut Vec<u8>,
        limit: usize,
        reader: &Cursor<'_>,
    ) -> Result<(), CompressionError> {
        if self.cluetbl[usize::from(node)] == Marker::Leaf {
            return push(out, node, limit, reader);
        }
        if depth >= MAX_CHASE_DEPTH {
            return Err(reader.corrupt("tree nesting exceeds node count"));
        }
        self.chase(
            self.left[usize::from(node)],
            depth + 1,
            out,
            limit,
            reader,
        )?;
        self.chase(
            self.right[usize::from(node)],
            depth + 1,
            out,
            limit,
            reader,
        )
    }
}

fn push(
    out: &mut Vec<u8>,
    byte: u8,
    limit: usize,
    reader: &Cursor<'_>,
) -> Result<(), CompressionError> {
    if out.len() >= limit {
        return Err(reader.corrupt("output exceeds declared size"));
    }
    out.push(byte);
    Ok(())
}
