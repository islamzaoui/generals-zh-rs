//! EA `RefPack` decoder.
//!
//! Ported from `Core/Libraries/Source/Compression/EAC/refdecode.cpp` at the
//! pinned revision. The stream header is a big-endian two-byte type followed
//! by a three- or four-byte size; the body is a sequence of literal and
//! back-reference opcodes ending with an end-of-stream literal.

use super::{CompressionError, Cursor, MAX_PREALLOCATION};

const CODEC: &str = "RefPack";

/// Decodes a `RefPack` stream (the container header has already been removed).
pub(super) fn decode(stream: &[u8], expected: usize) -> Result<Vec<u8>, CompressionError> {
    let mut reader = Cursor::new(stream, CODEC);
    let packtype = reader.be(2)?;
    let declared = if packtype & 0x8000 != 0 {
        if packtype & 0x100 != 0 {
            reader.skip(4)?;
        }
        reader.be(4)?
    } else {
        if packtype & 0x100 != 0 {
            reader.skip(3)?;
        }
        reader.be(3)?
    };
    if declared != expected {
        return Err(reader.corrupt("header size disagrees with container size"));
    }

    let mut out = Output::new(expected);
    loop {
        let first = usize::from(reader.u8()?);
        if first & 0x80 == 0 {
            // Short form: 2 header bytes, up to 3 literals, 3..=10 byte copy.
            let second = usize::from(reader.u8()?);
            out.literals(&mut reader, first & 3)?;
            let distance = ((first & 0x60) << 3) + second;
            out.copy_back(distance, ((first & 0x1c) >> 2) + 3, &reader)?;
        } else if first & 0x40 == 0 {
            // Int form: 3 header bytes, up to 3 literals, 4..=67 byte copy.
            let second = usize::from(reader.u8()?);
            let third = usize::from(reader.u8()?);
            out.literals(&mut reader, second >> 6)?;
            let distance = ((second & 0x3f) << 8) + third;
            out.copy_back(distance, (first & 0x3f) + 4, &reader)?;
        } else if first & 0x20 == 0 {
            // Very int form: 4 header bytes, up to 3 literals, 5..=1028 byte copy.
            let second = usize::from(reader.u8()?);
            let third = usize::from(reader.u8()?);
            let forth = usize::from(reader.u8()?);
            out.literals(&mut reader, first & 3)?;
            let distance = (((first & 0x10) >> 4) << 16) + (second << 8) + third;
            let count = (((first & 0x0c) >> 2) << 8) + forth + 5;
            out.copy_back(distance, count, &reader)?;
        } else {
            // Literal run, or the end-of-stream marker when the run exceeds 112.
            let run = ((first & 0x1f) << 2) + 4;
            if run <= 112 {
                out.literals(&mut reader, run)?;
            } else {
                out.literals(&mut reader, first & 3)?;
                break;
            }
        }
    }

    if out.len() != expected {
        return Err(reader.corrupt("decoded length disagrees with header"));
    }
    Ok(out.into_vec())
}

/// Output buffer that enforces the declared uncompressed size.
struct Output {
    bytes: Vec<u8>,
    limit: usize,
}

impl Output {
    fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::with_capacity(limit.min(MAX_PREALLOCATION)),
            limit,
        }
    }

    fn len(&self) -> usize {
        self.bytes.len()
    }

    fn into_vec(self) -> Vec<u8> {
        self.bytes
    }

    fn push(&mut self, byte: u8, reader: &Cursor<'_>) -> Result<(), CompressionError> {
        if self.bytes.len() >= self.limit {
            return Err(reader.corrupt("output exceeds declared size"));
        }
        self.bytes.push(byte);
        Ok(())
    }

    fn literals(&mut self, reader: &mut Cursor<'_>, count: usize) -> Result<(), CompressionError> {
        for _ in 0..count {
            let byte = reader.u8()?;
            self.push(byte, reader)?;
        }
        Ok(())
    }

    /// Copies `count` bytes starting `distance + 1` bytes back. Overlapping
    /// copies repeat recently written bytes, as the upstream byte loop does.
    fn copy_back(
        &mut self,
        distance: usize,
        count: usize,
        reader: &Cursor<'_>,
    ) -> Result<(), CompressionError> {
        if distance >= self.bytes.len() {
            return Err(reader.corrupt("back-reference before start of output"));
        }
        let start = self.bytes.len() - 1 - distance;
        for source in (start..).take(count) {
            let byte = self.bytes[source];
            self.push(byte, reader)?;
        }
        Ok(())
    }
}
