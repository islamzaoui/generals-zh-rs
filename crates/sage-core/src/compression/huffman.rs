//! EA `Huffman` decoder.
//!
//! Ported from `Core/Libraries/Source/Compression/EAC/huffdecode.cpp` at the
//! pinned revision. The upstream decoder is a 32-bit shift-register state
//! machine: it refills 16-bit big-endian words, decodes codes through an 8-bit
//! quick table and then a canonical 16-bit comparison table, and handles the
//! "clue" escape for run lengths and explicit bytes. The register arithmetic
//! below mirrors the upstream macros step for step so that the decoded bytes
//! match the upstream encoder exactly.
//!
//! Shift counts that the C source leaves undefined are masked to five bits,
//! which is what the MSVC x86 build does, so corrupt input cannot panic.

#![allow(
    // The register arithmetic mirrors the C source's signed and unsigned `int` semantics bit
    // for bit, so these casts are the port, not accidents.
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use super::{CompressionError, MAX_PREALLOCATION};

const CODEC: &str = "Huffman";

/// Quick-table length marker for the clue code (forces the slow path).
const CLUE_MARK: i32 = 96;
/// Quick-table length marker for codes longer than eight bits.
const LONG_CODE_MARK: u8 = 64;
/// Bound on the leapfrog walk for one code; a valid walk never exceeds one
/// full cycle of the 256-entry symbol space.
const MAX_LEAP_STEPS: usize = 512;
/// Bytes read past the end of the stream that decode as zero. The upstream
/// decoder prefetches ahead of the bits it consumes, so a small overrun is
/// normal; a large one means the stream is truncated.
const MAX_OVERRUN_BYTES: usize = 16;

/// Decodes a Huffman stream (the container header has already been removed).
pub(super) fn decode(stream: &[u8], expected: usize) -> Result<Vec<u8>, CompressionError> {
    let mut decoder = Decoder::new(stream);
    let (packtype, declared) = decoder.read_header()?;
    if declared != expected {
        return Err(corrupt("header size disagrees with container size"));
    }
    let tables = decoder.read_tables()?;
    let mut out = decoder.decode_symbols(&tables, expected)?;
    if out.len() != expected {
        return Err(corrupt("decoded length disagrees with header"));
    }
    undelta(packtype, &mut out);
    Ok(out)
}

/// Canonical code tables built from the stream header.
struct Tables {
    clue: u8,
    cluelen: i32,
    codetbl: [u8; 256],
    deltatbl: [u32; 17],
    cmptbl: [u32; 17],
    quick_code: [u8; 256],
    quick_len: [u8; 256],
}

struct Decoder<'a> {
    /// Index of the next unread stream byte (`qs` in the C source).
    qs: usize,
    overrun: usize,
    /// The 32-bit register holding the next bits, MSB first (`bits`).
    bits: u32,
    /// The last two words read, unshifted (`bitsunshifted`).
    bitsunshifted: u32,
    /// Count of valid bits in the register, offset by 16 (`bitsleft`).
    bitsleft: i32,
    data: &'a [u8],
}

impl<'a> Decoder<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            qs: 0,
            overrun: 0,
            bits: 0,
            bitsunshifted: 0,
            bitsleft: -16,
            data,
        }
    }

    fn next_byte(&mut self) -> u8 {
        let byte = if let Some(&byte) = self.data.get(self.qs) {
            byte
        } else {
            self.overrun += 1;
            0
        };
        self.qs += 1;
        byte
    }

    /// `GET16BITS`: shifts two more bytes into the unshifted register.
    fn get16(&mut self) {
        let high = u32::from(self.next_byte());
        self.bitsunshifted = high | self.bitsunshifted.wrapping_shl(8);
        let low = u32::from(self.next_byte());
        self.bitsunshifted = low | self.bitsunshifted.wrapping_shl(8);
    }

    /// `SQgetbits(v, n)`: consumes `n` bits, refilling when the register runs dry.
    /// A zero count only performs the refill check, as the macro does.
    fn getbits(&mut self, count: i32) -> u32 {
        let mut value = 0;
        if count != 0 {
            value = self.bits.wrapping_shr((32 - count) as u32);
            self.bits = self.bits.wrapping_shl(count as u32);
            self.bitsleft -= count;
        }
        if self.bitsleft < 0 {
            self.get16();
            self.bits = self.bitsunshifted.wrapping_shl((-self.bitsleft) as u32);
            self.bitsleft += 16;
        }
        value
    }

    /// `SQgetnum(v)`: reads a variable-length signed integer.
    fn getnum(&mut self) -> Result<i32, CompressionError> {
        if (self.bits as i32) < 0 {
            let value = self.getbits(3) as i32;
            return Ok(value - 4);
        }
        let mut n: i32;
        let mut value: u32;
        if (self.bits >> 16) != 0 {
            n = 2;
            loop {
                self.bits = self.bits.wrapping_shl(1);
                n += 1;
                // `do { ... } while ((int)bits >= 0)`: stop once the MSB is set.
                if (self.bits as i32) < 0 {
                    break;
                }
                if n > 32 {
                    return Err(corrupt("variable-length integer too long"));
                }
            }
            self.bits = self.bits.wrapping_shl(1);
            self.bitsleft -= n - 1;
            self.getbits(0);
            if n > 16 {
                let high = self.getbits(n - 16);
                let low = self.getbits(16);
                value = (low | high.wrapping_shl(16))
                    .wrapping_add(1u32.wrapping_shl(n as u32))
                    .wrapping_sub(4);
            } else {
                value = self.getbits(n);
                value = value
                    .wrapping_add(1u32.wrapping_shl(n as u32))
                    .wrapping_sub(4);
            }
        } else {
            n = 2;
            loop {
                n += 1;
                value = self.getbits(1);
                if value != 0 {
                    break;
                }
                if n > 32 {
                    return Err(corrupt("variable-length integer too long"));
                }
            }
            if n > 16 {
                let high = self.getbits(n - 16);
                let low = self.getbits(16);
                value = (low | high.wrapping_shl(16))
                    .wrapping_add(1u32.wrapping_shl(n as u32))
                    .wrapping_sub(4);
            } else {
                value = self.getbits(n);
                value = value
                    .wrapping_add(1u32.wrapping_shl(n as u32))
                    .wrapping_sub(4);
            }
        }
        Ok(value as i32)
    }

    /// Reads the type word and uncompressed length. Returns the type with the
    /// length-present flag cleared, and the declared length.
    fn read_header(&mut self) -> Result<(u32, usize), CompressionError> {
        self.getbits(0);
        let mut packtype = self.getbits(16);
        let length = if packtype & 0x8000 != 0 {
            if packtype & 0x100 != 0 {
                self.getbits(16);
                self.getbits(16);
            }
            packtype &= !0x100;
            let high = self.getbits(16);
            let low = self.getbits(16);
            low | (high << 16)
        } else {
            if packtype & 0x100 != 0 {
                self.getbits(8);
                self.getbits(16);
            }
            packtype &= !0x100;
            let high = self.getbits(8);
            let low = self.getbits(16);
            low | (high << 16)
        };
        self.check_overrun()?;
        Ok((packtype, length as usize))
    }

    fn check_overrun(&self) -> Result<(), CompressionError> {
        if self.overrun > MAX_OVERRUN_BYTES {
            return Err(CompressionError::Truncated { codec: CODEC });
        }
        Ok(())
    }

    /// The canonical code length for the 16-bit decode: the first width whose
    /// threshold exceeds the top 16 bits of the register (`cmptbl` search).
    fn canonical_width(&self, t: &Tables) -> Result<i32, CompressionError> {
        let cmp = self.bits >> 16;
        let mut width = 8usize;
        loop {
            width += 1;
            if width >= t.cmptbl.len() {
                return Err(corrupt("code exceeds 16 bits"));
            }
            if cmp < t.cmptbl[width] {
                return Ok(width as i32);
            }
        }
    }

    /// Reads the clue byte, the per-length code counts, the leapfrog symbol
    /// order, and builds the 8-bit quick tables.
    fn read_tables(&mut self) -> Result<Tables, CompressionError> {
        let clue = self.getbits(8) as u8;
        let mut numchars: i32 = 0;
        let mut numbits: usize = 1;
        let mut basecmp: u32 = 0;
        let mut bitnumtbl = [0i32; 17];
        let mut deltatbl = [0u32; 17];
        let mut cmptbl = [0u32; 17];
        loop {
            if numbits >= 16 {
                return Err(corrupt("code length table too deep"));
            }
            basecmp = basecmp.wrapping_shl(1);
            deltatbl[numbits] = basecmp.wrapping_sub(numchars as u32);
            let bitnum = self.getnum()?;
            bitnumtbl[numbits] = bitnum;
            numchars = numchars.wrapping_add(bitnum);
            basecmp = basecmp.wrapping_add(bitnum as u32);
            let mut cmp = 0u32;
            if bitnum != 0 {
                cmp = basecmp.wrapping_shl((16 - numbits as i32) as u32) & 0xffff;
            }
            cmptbl[numbits] = cmp;
            numbits += 1;
            if bitnum != 0 && cmp == 0 {
                break;
            }
        }
        if !(0..=256).contains(&numchars) {
            return Err(corrupt("symbol count out of range"));
        }
        let mostbits = numbits - 1;
        cmptbl[mostbits] = 0xffff_ffff;

        let mut codetbl = [0u8; 256];
        let mut leap = [false; 256];
        let mut nextchar: u8 = 255;
        for code in codetbl.iter_mut().take(numchars as usize) {
            let mut leapdelta = self.getnum()? + 1;
            let mut steps = 0usize;
            loop {
                nextchar = nextchar.wrapping_add(1);
                if !leap[usize::from(nextchar)] {
                    leapdelta -= 1;
                }
                steps += 1;
                if leapdelta == 0 {
                    break;
                }
                if steps > MAX_LEAP_STEPS {
                    return Err(corrupt("leapfrog walk does not terminate"));
                }
            }
            leap[usize::from(nextchar)] = true;
            *code = nextchar;
        }
        self.check_overrun()?;

        let mut quick_code = [0u8; 256];
        let mut quick_len = [LONG_CODE_MARK; 256];
        let mut cluelen = 0i32;
        let mut codeidx = 0usize;
        let mut qidx = 0usize;
        for (bits, &bitnum) in bitnumtbl.iter().enumerate().take(mostbits + 1).skip(1) {
            if bits >= 9 {
                break;
            }
            if bitnum < 0 {
                return Err(corrupt("negative code count"));
            }
            let entries = 1usize << (8 - bits);
            for _ in 0..bitnum {
                if codeidx >= numchars as usize {
                    return Err(corrupt("code count exceeds symbol count"));
                }
                let nextcode = codetbl[codeidx];
                codeidx += 1;
                let mut nextlen = bits as u8;
                if nextcode == clue {
                    cluelen = bits as i32;
                    nextlen = CLUE_MARK as u8;
                }
                for _ in 0..entries {
                    if qidx >= 256 {
                        return Err(corrupt("quick table overflow"));
                    }
                    quick_code[qidx] = nextcode;
                    quick_len[qidx] = nextlen;
                    qidx += 1;
                }
            }
        }

        Ok(Tables {
            clue,
            cluelen,
            codetbl,
            deltatbl,
            cmptbl,
            quick_code,
            quick_len,
        })
    }

    /// The main decode loop (`for (;;)` in the C source). Each step either
    /// emits at least one byte or ends the stream, so the loop is bounded by
    /// the declared output length.
    fn decode_symbols(
        &mut self,
        t: &Tables,
        limit: usize,
    ) -> Result<Vec<u8>, CompressionError> {
        let mut out = Vec::with_capacity(limit.min(MAX_PREALLOCATION));
        let mut step = Step::NextLoop;
        let mut numbits: i32 = 0;
        loop {
            self.check_overrun()?;
            match step {
                Step::Quick => {
                    // Start of the fast loop body: emit from the quick table,
                    // then refill and realign the register.
                    push(&mut out, t.quick_code[(self.bits >> 24) as usize], limit)?;
                    self.get16();
                    self.bits = self.bitsunshifted.wrapping_shl((16 - self.bitsleft) as u32);
                    step = Step::NextLoop;
                }
                Step::NextLoop => {
                    numbits = i32::from(t.quick_len[(self.bits >> 24) as usize]);
                    self.bitsleft -= numbits;
                    if self.bitsleft >= 0 {
                        loop {
                            push(&mut out, t.quick_code[(self.bits >> 24) as usize], limit)?;
                            self.bits = self.bits.wrapping_shl(numbits as u32);
                            numbits = i32::from(t.quick_len[(self.bits >> 24) as usize]);
                            self.bitsleft -= numbits;
                            if self.bitsleft < 0 {
                                break;
                            }
                        }
                    }
                    self.bitsleft += 16;
                    if self.bitsleft >= 0 {
                        step = Step::Quick;
                    } else {
                        self.bitsleft = self.bitsleft - 16 + numbits;
                        step = Step::Slow;
                    }
                }
                Step::Slow => {
                    // 16-bit canonical decode for codes the quick table cannot resolve.
                    numbits = if numbits == CLUE_MARK {
                        t.cluelen
                    } else {
                        self.canonical_width(t)?
                    };
                    if !(0..t.deltatbl.len() as i32).contains(&numbits) {
                        return Err(corrupt("code length out of range"));
                    }
                    let index_bits = self.bits.wrapping_shr((32 - numbits) as u32);
                    self.bits = self.bits.wrapping_shl(numbits as u32);
                    self.bitsleft -= numbits;
                    let slot = index_bits.wrapping_sub(t.deltatbl[numbits as usize]);
                    let code = *t
                        .codetbl
                        .get(slot as usize)
                        .ok_or_else(|| corrupt("symbol index out of range"))?;
                    if code != t.clue && self.bitsleft >= 0 {
                        push(&mut out, code, limit)?;
                        step = Step::NextLoop;
                        continue;
                    }
                    if self.bitsleft < 0 {
                        self.get16();
                        self.bits = self.bitsunshifted.wrapping_shl((-self.bitsleft) as u32);
                        self.bitsleft += 16;
                    }
                    if code != t.clue {
                        push(&mut out, code, limit)?;
                        step = Step::NextLoop;
                        continue;
                    }
                    // Clue: a run of the previous byte, or an explicit byte or end marker.
                    let runlen = self.getnum()?;
                    if runlen != 0 {
                        let previous = *out
                            .last()
                            .ok_or_else(|| corrupt("run without a preceding byte"))?;
                        let count = if runlen > 0 { runlen as usize } else { 1 };
                        for _ in 0..count {
                            push(&mut out, previous, limit)?;
                        }
                        step = Step::NextLoop;
                        continue;
                    }
                    if self.getbits(1) != 0 {
                        break;
                    }
                    let explicit = self.getbits(8) as u8;
                    push(&mut out, explicit, limit)?;
                    step = Step::NextLoop;
                }
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Top of the fast loop body (`do { ... } while` entry from the quick path).
    Quick,
    /// The `nextloop:` label: look up the next quick code.
    NextLoop,
    /// The 16-bit canonical decode section.
    Slow,
}

fn push(out: &mut Vec<u8>, byte: u8, limit: usize) -> Result<(), CompressionError> {
    if out.len() >= limit {
        return Err(corrupt("output exceeds declared size"));
    }
    out.push(byte);
    Ok(())
}

/// Reverses the optional delta (`0x32fb`) or accelerated (`0x34fb`) transforms
/// applied by the encoder before entropy coding.
fn undelta(packtype: u32, out: &mut [u8]) {
    match packtype {
        0x32fb | 0xb2fb => {
            let mut running: i32 = 0;
            for byte in out.iter_mut() {
                running = running.wrapping_add(i32::from(*byte));
                *byte = running as u8;
            }
        }
        0x34fb | 0xb4fb => {
            let mut running: i32 = 0;
            let mut accumulated: i32 = 0;
            for byte in out.iter_mut() {
                running = running.wrapping_add(i32::from(*byte));
                accumulated = accumulated.wrapping_add(running);
                *byte = accumulated as u8;
            }
        }
        _ => {}
    }
}

fn corrupt(reason: &'static str) -> CompressionError {
    CompressionError::Corrupt {
        codec: CODEC,
        reason,
    }
}
