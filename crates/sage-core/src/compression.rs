//! Compressed-data container dispatch and decompression entry points.
//!
//! Ported from `Core/Libraries/Source/Compression/CompressionManager.cpp` and
//! `Core/Libraries/Source/Compression/Compression.h` at the pinned revision.
//! Every compressed blob starts with a four-byte ASCII tag, followed by a
//! little-endian `i32` uncompressed size, followed by the codec stream.
//!
//! Decoders are bounds-checked: a truncated or inconsistent stream is reported
//! as a [`CompressionError`] instead of reading or writing out of range. The
//! ZLIB family (`ZL1`..`ZL9`) is decoded with `flate2`, which accepts the same
//! zlib framing that `compress2` produces upstream.
//!
//! C++ provenance: `Core/Libraries/Source/Compression/EAC/refdecode.cpp`,
//! `btreedecode.cpp`, `huffdecode.cpp` and
//! `Core/Libraries/Source/Compression/LZHCompress/NoxCompress.cpp`.

use std::io::Read;

mod btree;
mod huffman;
mod lzhl;
mod ref_pack;

/// Size of the tag plus uncompressed-length header that wraps every codec stream.
const CONTAINER_HEADER_LEN: usize = 8;

/// Compression container kinds, in the upstream `CompressionType` order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionType {
    /// Not compressed (no recognized tag).
    None,
    /// EA `RefPack` (`EAR`).
    RefPack,
    /// Nox LZHL (`NOX`).
    NoxLzh,
    /// ZLIB level 1 (`ZL1`).
    Zlib1,
    /// ZLIB level 2 (`ZL2`).
    Zlib2,
    /// ZLIB level 3 (`ZL3`).
    Zlib3,
    /// ZLIB level 4 (`ZL4`).
    Zlib4,
    /// ZLIB level 5 (`ZL5`).
    Zlib5,
    /// ZLIB level 6 (`ZL6`).
    Zlib6,
    /// ZLIB level 7 (`ZL7`).
    Zlib7,
    /// ZLIB level 8 (`ZL8`).
    Zlib8,
    /// ZLIB level 9 (`ZL9`).
    Zlib9,
    /// EA `BTree` (`EAB`).
    BTree,
    /// EA Huffman (`EAH`).
    Huff,
}

/// Errors raised while decoding a compressed container.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CompressionError {
    /// The data does not start with a recognized compression tag.
    #[error("data is not in a supported compression container")]
    Unsupported,
    /// The stream ended before the codec finished.
    #[error("{codec} stream is truncated")]
    Truncated {
        /// Codec name for diagnostics.
        codec: &'static str,
    },
    /// The stream is internally inconsistent (bad back-reference, table, or size).
    #[error("{codec} stream is corrupt: {reason}")]
    Corrupt {
        /// Codec name for diagnostics.
        codec: &'static str,
        /// What was wrong.
        reason: &'static str,
    },
    /// The decoded length does not match the length recorded in the container.
    #[error("{codec} stream decoded {actual} bytes, container declares {expected}")]
    SizeMismatch {
        /// Codec name for diagnostics.
        codec: &'static str,
        /// Size recorded in the container header.
        expected: usize,
        /// Size the codec actually produced.
        actual: usize,
    },
}

/// Returns the container kind named by the first four bytes of `data`.
///
/// Inputs shorter than the eight-byte container header are never compressed,
/// matching `CompressionManager::getCompressionType`.
#[must_use]
pub fn compression_type(data: &[u8]) -> CompressionType {
    if data.len() < CONTAINER_HEADER_LEN {
        return CompressionType::None;
    }
    match &data[..4] {
        b"NOX\0" => CompressionType::NoxLzh,
        b"ZL1\0" => CompressionType::Zlib1,
        b"ZL2\0" => CompressionType::Zlib2,
        b"ZL3\0" => CompressionType::Zlib3,
        b"ZL4\0" => CompressionType::Zlib4,
        b"ZL5\0" => CompressionType::Zlib5,
        b"ZL6\0" => CompressionType::Zlib6,
        b"ZL7\0" => CompressionType::Zlib7,
        b"ZL8\0" => CompressionType::Zlib8,
        b"ZL9\0" => CompressionType::Zlib9,
        b"EAB\0" => CompressionType::BTree,
        b"EAH\0" => CompressionType::Huff,
        b"EAR\0" => CompressionType::RefPack,
        _ => CompressionType::None,
    }
}

/// Returns `true` when `data` carries a recognized compression container tag.
///
/// Port of `CompressionManager::isDataCompressed`.
#[must_use]
pub fn is_data_compressed(data: &[u8]) -> bool {
    compression_type(data) != CompressionType::None
}

/// Returns the decompressed size recorded in the container, or `data.len()`
/// for uncompressed input.
///
/// Port of `CompressionManager::getUncompressedSize`. The recorded size is
/// read as a little-endian `i32`, as the upstream `*(Int *)(mem + 4)` read does.
#[must_use]
pub fn uncompressed_size(data: &[u8]) -> usize {
    if data.len() < CONTAINER_HEADER_LEN {
        return data.len();
    }
    if compression_type(data) == CompressionType::None {
        return data.len();
    }
    let raw = i32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    usize::try_from(raw).unwrap_or(0)
}

/// Decompresses a complete container (tag, size, and codec stream).
///
/// Port of `CompressionManager::decompressData`. The decoded length must equal
/// the size recorded in the container header.
///
/// # Errors
///
/// Returns [`CompressionError`] for unrecognized containers, truncated or
/// corrupt streams, and streams whose decoded size disagrees with the header.
pub fn decompress_data(data: &[u8]) -> Result<Vec<u8>, CompressionError> {
    let kind = compression_type(data);
    if kind == CompressionType::None {
        return Err(CompressionError::Unsupported);
    }
    let expected = uncompressed_size(data);
    let stream = &data[CONTAINER_HEADER_LEN..];
    let output = match kind {
        CompressionType::RefPack => ref_pack::decode(stream, expected)?,
        CompressionType::BTree => btree::decode(stream, expected)?,
        CompressionType::Huff => huffman::decode(stream, expected)?,
        CompressionType::NoxLzh => lzhl::decode(stream, expected)?,
        CompressionType::Zlib1
        | CompressionType::Zlib2
        | CompressionType::Zlib3
        | CompressionType::Zlib4
        | CompressionType::Zlib5
        | CompressionType::Zlib6
        | CompressionType::Zlib7
        | CompressionType::Zlib8
        | CompressionType::Zlib9 => decode_zlib(stream, expected)?,
        CompressionType::None => return Err(CompressionError::Unsupported),
    };
    if output.len() != expected {
        return Err(CompressionError::SizeMismatch {
            codec: codec_name(kind),
            expected,
            actual: output.len(),
        });
    }
    Ok(output)
}

fn codec_name(kind: CompressionType) -> &'static str {
    match kind {
        CompressionType::None => "none",
        CompressionType::RefPack => "RefPack",
        CompressionType::NoxLzh => "NoxLZH",
        CompressionType::Zlib1
        | CompressionType::Zlib2
        | CompressionType::Zlib3
        | CompressionType::Zlib4
        | CompressionType::Zlib5
        | CompressionType::Zlib6
        | CompressionType::Zlib7
        | CompressionType::Zlib8
        | CompressionType::Zlib9 => "ZLIB",
        CompressionType::BTree => "BTree",
        CompressionType::Huff => "Huffman",
    }
}

fn decode_zlib(stream: &[u8], expected: usize) -> Result<Vec<u8>, CompressionError> {
    let mut out = Vec::with_capacity(expected.min(MAX_PREALLOCATION));
    let mut decoder = flate2::read::ZlibDecoder::new(stream);
    // Bound the read at the declared size plus one byte so an oversized stream
    // is detected as a size mismatch instead of being fully inflated.
    let limit = u64::try_from(expected)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    decoder
        .by_ref()
        .take(limit)
        .read_to_end(&mut out)
        .map_err(|_| CompressionError::Corrupt {
            codec: "ZLIB",
            reason: "invalid zlib data",
        })?;
    Ok(out)
}

/// Upper bound on speculative output reservation derived from untrusted headers.
pub(crate) const MAX_PREALLOCATION: usize = 1 << 22;

/// Bounds-checked big-endian byte cursor shared by the byte-oriented codecs.
pub(crate) struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
    codec: &'static str,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(data: &'a [u8], codec: &'static str) -> Self {
        Self {
            data,
            pos: 0,
            codec,
        }
    }

    pub(crate) fn u8(&mut self) -> Result<u8, CompressionError> {
        let byte = *self
            .data
            .get(self.pos)
            .ok_or(CompressionError::Truncated { codec: self.codec })?;
        self.pos += 1;
        Ok(byte)
    }

    pub(crate) fn skip(&mut self, count: usize) -> Result<(), CompressionError> {
        if self.data.len() - self.pos < count {
            return Err(CompressionError::Truncated { codec: self.codec });
        }
        self.pos += count;
        Ok(())
    }

    /// Reads `count` bytes as a big-endian unsigned integer (`ggetm`).
    pub(crate) fn be(&mut self, count: usize) -> Result<usize, CompressionError> {
        let mut value = 0usize;
        for _ in 0..count {
            value = (value << 8) | usize::from(self.u8()?);
        }
        Ok(value)
    }

    pub(crate) fn corrupt(&self, reason: &'static str) -> CompressionError {
        CompressionError::Corrupt {
            codec: self.codec,
            reason,
        }
    }
}
