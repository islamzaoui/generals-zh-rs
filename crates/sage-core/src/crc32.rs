//! IEEE CRC-32 implementation used by SAGE asset and simulation checksums.

/// Incremental IEEE CRC-32 accumulator using the reflected polynomial 0xEDB88320.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crc32 {
    state: u32,
}

impl Default for Crc32 {
    fn default() -> Self {
        Self::new()
    }
}

impl Crc32 {
    /// Creates an empty CRC-32 accumulator.
    #[must_use]
    pub const fn new() -> Self {
        Self { state: !0 }
    }

    /// Adds bytes to the checksum.
    pub fn update(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u32::from(byte);
            for _ in 0..8 {
                let mask = 0_u32.wrapping_sub(self.state & 1);
                self.state = (self.state >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
    }

    /// Returns the finalized checksum without consuming the accumulator.
    #[must_use]
    pub const fn finalize(self) -> u32 {
        !self.state
    }
}

/// Computes the IEEE CRC-32 checksum of a byte slice.
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut checksum = Crc32::new();
    checksum.update(bytes);
    checksum.finalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn incremental_updates_match_single_update() {
        let mut checksum = Crc32::new();
        checksum.update(b"1234");
        checksum.update(b"56789");
        assert_eq!(checksum.finalize(), crc32(b"123456789"));
    }

    #[test]
    fn empty_input_has_zero_checksum() {
        assert_eq!(crc32(b""), 0);
    }
}
