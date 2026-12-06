//! Nox LZHL decoder (`NOX` container).
//!
//! Ported from the LZH-Light 1.0 decoder that upstream links through
//! `Core/Libraries/Source/Compression/LZHCompress/NoxCompress.cpp`
//! (`DecompressMemory`). The LZHL library is not part of the pinned
//! submodule: `cmake/lzhl.cmake` fetches `TheSuperHackers/lzhl-1.0` at commit
//! `dfd96e2ca64adaddb35dd4ebadd6add7d5586783`, and this port follows the
//! decoder files of that commit: `Lzhl.cpp`, `Lz.cpp` (`LZBuffer`), `Huff.cpp`
//! (`LZHLDecompressor::decompress`, `HuffStat::makeSortedTmp`), and the data
//! tables `hdec_g.tbl` and `hdec_s.tbl`.
//!
//! The stream is a sequence of blocks. Each block is a run of Huffman-coded
//! symbols (literals, matches, table rebuilds) ended by an end-of-block symbol.
//! The symbol table, group table, adaptive statistics, bit register, and the
//! 64 KiB history window persist across blocks, as they do in the upstream
//! decompressor object.

#![allow(
    // The register arithmetic mirrors the C source's signed and unsigned `int` semantics bit
    // for bit, so these casts are the port, not accidents.
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use super::{CompressionError, MAX_PREALLOCATION};

const CODEC: &str = "NoxLZH";

const NHUFFSYMBOLS: usize = 256 + 16 + 2;
const SYMBOL_REBUILD: usize = NHUFFSYMBOLS - 2;
const SYMBOL_END: usize = NHUFFSYMBOLS - 1;
/// Smallest match the format encodes (`LZMIN`).
const LZMIN: usize = 4;
/// History window size, `1 << LZBUFBITS` with `LZBUFBITS = 16`.
const LZBUFSIZE: usize = 1 << 16;
const LZBUFMASK: u32 = (LZBUFSIZE as u32) - 1;
/// Distance bits not carried by the dispatch prefix (`LZBUFBITS - 7`).
const DISTANCE_SHIFT: u32 = 9;

/// Match-length extra-bit table for symbols 264..=271: `(extra bits, base)`.
const MATCH_OVER: [(u32, usize); 8] = [
    (1, 8),
    (2, 10),
    (3, 14),
    (4, 22),
    (5, 38),
    (6, 70),
    (7, 134),
    (8, 262),
];

/// Distance prefix table: `(extra bits, base)` indexed by the 3-bit prefix.
const DISTANCE_PREFIX: [(u32, usize); 8] = [
    (0, 0),
    (0, 1),
    (1, 2),
    (2, 4),
    (3, 8),
    (4, 16),
    (5, 32),
    (6, 64),
];

/// Initial group table (`hdec_g.tbl`): `(bit count, first symbol index)`.
const GROUP_TABLE0: [(u32, usize); 16] = [
    (2, 0),
    (3, 4),
    (3, 12),
    (4, 20),
    (4, 36),
    (4, 52),
    (4, 68),
    (4, 84),
    (4, 100),
    (4, 116),
    (4, 132),
    (4, 148),
    (4, 164),
    (5, 180),
    (5, 212),
    (5, 244),
];

/// Initial symbol table (`hdec_s.tbl`): a permutation of `0..NHUFFSYMBOLS`.
const SYMBOL_TABLE0: [u16; NHUFFSYMBOLS] = [
    256, 257, 258, 259, 260, 261, 262, 263, 264, 265, 266, 267, 268, 269, 270, 271, 0, 32, 48, 255,
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26,
    27, 28, 29, 30, 31, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 49, 50, 51, 52,
    53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76,
    77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99,
    100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118,
    119, 120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137,
    138, 139, 140, 141, 142, 143, 144, 145, 146, 147, 148, 149, 150, 151, 152, 153, 154, 155, 156,
    157, 158, 159, 160, 161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171, 172, 173, 174, 175,
    176, 177, 178, 179, 180, 181, 182, 183, 184, 185, 186, 187, 188, 189, 190, 191, 192, 193, 194,
    195, 196, 197, 198, 199, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 210, 211, 212, 213,
    214, 215, 216, 217, 218, 219, 220, 221, 222, 223, 224, 225, 226, 227, 228, 229, 230, 231, 232,
    233, 234, 235, 236, 237, 238, 239, 240, 241, 242, 243, 244, 245, 246, 247, 248, 249, 250, 251,
    252, 253, 254, 272, 273,
];

/// Decodes a NOX container body (the eight-byte container header removed).
pub(super) fn decode(stream: &[u8], expected: usize) -> Result<Vec<u8>, CompressionError> {
    if stream.len() < 4 {
        return Err(CompressionError::Truncated { codec: CODEC });
    }
    let mut decoder = Decoder::new();
    let mut out = Vec::with_capacity(expected.min(MAX_PREALLOCATION));
    let mut src = 0usize;
    // Mirrors `DecompressMemory`: keep calling the block decoder while input
    // remains. A failed block ends the loop; the size check below decides.
    while src < stream.len() {
        if decoder
            .decode_block(stream, &mut src, &mut out, expected)
            .is_err()
        {
            break;
        }
    }
    if out.len() != expected {
        return Err(CompressionError::SizeMismatch {
            codec: CODEC,
            expected,
            actual: out.len(),
        });
    }
    Ok(out)
}

/// Block decoding failed (`FALSE` in the upstream decompressor).
struct BlockError;

#[derive(Clone, Copy)]
struct Group {
    nbits: u32,
    pos: usize,
}

struct Decoder {
    /// Pending bits, MSB first (`bits`). Persists across blocks.
    bits: u32,
    /// Valid bits in `bits`, reset at the start of every block (`nBits`).
    nbits: u32,
    groups: [Group; 16],
    symbols: [u16; NHUFFSYMBOLS],
    stat: [i16; NHUFFSYMBOLS],
    /// Circular history window (`LZBuffer::buf`).
    history: Vec<u8>,
    /// Position of the next history write (`LZBuffer::bufPos`).
    history_pos: u32,
}

impl Decoder {
    fn new() -> Self {
        let groups = GROUP_TABLE0.map(|(nbits, pos)| Group { nbits, pos });
        Self {
            bits: 0,
            nbits: 0,
            groups,
            symbols: SYMBOL_TABLE0,
            stat: [0; NHUFFSYMBOLS],
            history: vec![0; LZBUFSIZE],
            history_pos: 0,
        }
    }

    /// `_get`: returns `n` bits (`n <= 8`) or `-1` when the input is exhausted.
    fn get(&mut self, src: &[u8], pos: &mut usize, n: u32) -> i32 {
        if self.nbits < n {
            let Some(&byte) = src.get(*pos) else {
                self.nbits = 0;
                return -1;
            };
            *pos += 1;
            self.bits |= u32::from(byte) << (24 - self.nbits);
            self.nbits += 8;
        }
        let value = self.bits >> (32 - n);
        self.bits <<= n;
        self.nbits -= n;
        value as i32
    }

    /// `get` for a value that must be present; `-1` becomes a block error.
    fn take(&mut self, src: &[u8], pos: &mut usize, n: u32) -> Result<usize, BlockError> {
        let value = self.get(src, pos, n);
        usize::try_from(value).map_err(|_| BlockError)
    }

    /// `LZHLDecompressor::decompress`: decodes symbols until the end-of-block
    /// symbol. `src` is advanced only when the block completes.
    fn decode_block(
        &mut self,
        stream: &[u8],
        src: &mut usize,
        out: &mut Vec<u8>,
        limit: usize,
    ) -> Result<(), BlockError> {
        let mut pos = *src;
        self.nbits = 0;
        loop {
            let grp = self.take(stream, &mut pos, 4)?;
            let group = self.groups[grp];
            let symbol = if group.nbits == 0 {
                let Some(&symbol) = self.symbols.get(group.pos) else {
                    return Err(BlockError);
                };
                usize::from(symbol)
            } else {
                let got = self.take(stream, &mut pos, group.nbits)?;
                let index = group.pos + got;
                if index >= NHUFFSYMBOLS {
                    return Err(BlockError);
                }
                usize::from(self.symbols[index])
            };
            self.stat[symbol] = self.stat[symbol].wrapping_add(1);

            if symbol < 256 {
                if out.len() >= limit {
                    return Err(BlockError);
                }
                out.push(symbol as u8);
                self.history_write(&[symbol as u8]);
                continue;
            }
            if symbol == SYMBOL_REBUILD {
                self.rebuild_tables(stream, &mut pos)?;
                continue;
            }
            if symbol == SYMBOL_END {
                *src = pos;
                return Ok(());
            }

            let match_over = if symbol < 256 + 8 {
                symbol - 256
            } else {
                let (extra_bits, base) = MATCH_OVER[symbol - 256 - 8];
                base + self.take(stream, &mut pos, extra_bits)?
            };

            let prefix = self.take(stream, &mut pos, 3)?;
            let (prefix_bits, prefix_base) = DISTANCE_PREFIX[prefix];
            let mut bits_left = prefix_bits + 16 - 7;
            let mut distance = 0usize;
            if bits_left > 8 {
                bits_left -= 8;
                distance |= self.take(stream, &mut pos, 8)? << bits_left;
            }
            distance |= self.take(stream, &mut pos, bits_left)?;
            distance += prefix_base << DISTANCE_SHIFT;

            let match_len = match_over + LZMIN;
            if out.len() + match_len > limit || distance == 0 || distance > LZBUFSIZE {
                return Err(BlockError);
            }
            self.copy_match(out, distance, match_len);
        }
    }

    /// Appends a back-reference of `len` bytes at `distance` behind the output
    /// and records the copied bytes in the history window.
    fn copy_match(&mut self, out: &mut Vec<u8>, distance: usize, len: usize) {
        let base = out.len();
        let start = self.history_pos.wrapping_sub(distance as u32);
        let from_history = len.min(distance);
        for offset in 0..from_history {
            let index = (start.wrapping_add(offset as u32) & LZBUFMASK) as usize;
            out.push(self.history[index]);
        }
        // Remaining bytes overlap the output being produced (LZ77 semantics).
        for _ in from_history..len {
            let byte = out[out.len() - distance];
            out.push(byte);
        }
        let copied: Vec<u8> = out[base..].to_vec();
        self.history_write(&copied);
    }

    fn history_write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            let index = (self.history_pos & LZBUFMASK) as usize;
            self.history[index] = byte;
            self.history_pos = self.history_pos.wrapping_add(1);
        }
    }

    /// Symbol `NHUFFSYMBOLS - 2`: halves the statistics, re-sorts the symbols
    /// by frequency, and reads the 16 group lengths.
    fn rebuild_tables(&mut self, stream: &[u8], pos: &mut usize) -> Result<(), BlockError> {
        let mut ranked: Vec<(i16, usize)> = Vec::with_capacity(NHUFFSYMBOLS);
        for symbol in 0..NHUFFSYMBOLS {
            ranked.push((self.stat[symbol], symbol));
            self.stat[symbol] >>= 1;
        }
        // Upstream sorts by count (descending), ties by symbol (descending).
        // The comparator is a strict total order, so any correct sort agrees.
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        for (slot, (_, symbol)) in ranked.iter().enumerate() {
            self.symbols[slot] = *symbol as u16;
        }

        let mut last_nbits: u32 = 0;
        let mut next_pos: usize = 0;
        for index in 0..self.groups.len() {
            let mut run: u32 = 0;
            // `for (n = 0;; ++n) if (_get(1)) break;` where -1 also breaks.
            while self.get(stream, pos, 1) == 0 {
                run += 1;
                if run > 16 {
                    return Err(BlockError);
                }
            }
            last_nbits += run;
            if last_nbits > 8 {
                return Err(BlockError);
            }
            self.groups[index] = Group {
                nbits: last_nbits,
                pos: next_pos,
            };
            next_pos += 1usize << last_nbits;
        }
        Ok(())
    }
}
