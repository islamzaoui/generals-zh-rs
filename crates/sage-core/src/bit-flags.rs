//! Fixed-width deterministic bit flags corresponding to `GeneralsMD`'s `BitFlags`.
//!
//! Ported from: GeneralsMD/Code/GameEngine/Include/Common/BitFlags.h

use std::fmt::Write as _;
use std::ops::{BitAnd, BitOr, Not};

/// A fixed-width bit set with explicit bounds and deterministic word ordering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitFlags<const N: usize> {
    words: Vec<u64>,
}

impl<const N: usize> Default for BitFlags<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> BitFlags<N> {
    /// Creates an empty flag set.
    #[must_use]
    pub fn new() -> Self {
        Self {
            words: vec![0; N.div_ceil(64)],
        }
    }

    /// Creates a flag set with every valid bit enabled.
    #[must_use]
    pub fn all_set() -> Self {
        let mut value = Self {
            words: vec![u64::MAX; N.div_ceil(64)],
        };
        value.clear_unused_bits();
        value
    }

    /// Creates a set from the low 64 bits of an integer mask.
    #[must_use]
    pub fn from_mask(mask: u32) -> Self {
        let mut value = Self::new();
        if let Some(first) = value.words.first_mut() {
            *first = u64::from(mask);
        }
        value.clear_unused_bits();
        value
    }

    /// Creates a set with the specified bit indices enabled.
    #[must_use]
    pub fn from_indices(indices: impl IntoIterator<Item = usize>) -> Self {
        let mut value = Self::new();
        for index in indices {
            let _ = value.set(index, true);
        }
        value
    }

    /// Returns the number of representable bits.
    #[must_use]
    pub const fn size(&self) -> usize {
        N
    }

    /// Returns whether an index is representable and enabled.
    #[must_use]
    pub fn test(&self, index: usize) -> bool {
        if index >= N {
            return false;
        }
        self.words[index / 64] & (1_u64 << (index % 64)) != 0
    }

    /// Sets or clears a bit. Returns false rather than panicking for an invalid index.
    pub fn set(&mut self, index: usize, enabled: bool) -> bool {
        if index >= N {
            return false;
        }
        let mask = 1_u64 << (index % 64);
        if enabled {
            self.words[index / 64] |= mask;
        } else {
            self.words[index / 64] &= !mask;
        }
        true
    }

    /// Enables all valid bits.
    pub fn set_all(&mut self) {
        self.words.fill(u64::MAX);
        self.clear_unused_bits();
    }

    /// Clears all bits.
    pub fn clear(&mut self) {
        self.words.fill(0);
    }

    /// Flips all valid bits.
    pub fn flip(&mut self) {
        for word in &mut self.words {
            *word = !*word;
        }
        self.clear_unused_bits();
    }

    /// Returns true when at least one bit is enabled.
    #[must_use]
    pub fn any(&self) -> bool {
        self.words.iter().any(|word| *word != 0)
    }

    /// Returns true when no bits are enabled.
    #[must_use]
    pub fn none(&self) -> bool {
        !self.any()
    }

    /// Returns the number of enabled bits.
    #[must_use]
    pub fn count(&self) -> usize {
        self.words
            .iter()
            .map(|word| word.count_ones() as usize)
            .sum()
    }

    /// Tests whether any bit enabled in `other` is enabled here.
    #[must_use]
    pub fn test_for_any(&self, other: &Self) -> bool {
        self.any_intersection_with(other)
    }

    /// Tests whether every bit enabled in `other` is enabled here.
    #[must_use]
    pub fn test_for_all(&self, other: &Self) -> bool {
        self.words
            .iter()
            .zip(&other.words)
            .all(|(left, right)| *left & *right == *right)
    }

    /// Tests whether no bit enabled in `other` is enabled here.
    #[must_use]
    pub fn test_for_none(&self, other: &Self) -> bool {
        !self.any_intersection_with(other)
    }

    /// Counts enabled bits common to both sets.
    #[must_use]
    pub fn count_intersection(&self, other: &Self) -> usize {
        self.words
            .iter()
            .zip(&other.words)
            .map(|(a, b)| (*a & *b).count_ones() as usize)
            .sum()
    }

    /// Counts bits enabled in `other` but disabled here.
    #[must_use]
    pub fn count_inverse_intersection(&self, other: &Self) -> usize {
        self.words
            .iter()
            .zip(&other.words)
            .map(|(a, b)| ((!*a) & *b).count_ones() as usize)
            .sum()
    }

    /// Returns whether any bits intersect.
    #[must_use]
    pub fn any_intersection_with(&self, other: &Self) -> bool {
        self.words
            .iter()
            .zip(&other.words)
            .any(|(a, b)| *a & *b != 0)
    }

    /// Clears every bit enabled in `other`.
    pub fn clear_flags(&mut self, other: &Self) {
        for (word, mask) in self.words.iter_mut().zip(&other.words) {
            *word &= !mask;
        }
    }

    /// Enables every bit enabled in `other`.
    pub fn set_flags(&mut self, other: &Self) {
        for (word, mask) in self.words.iter_mut().zip(&other.words) {
            *word |= mask;
        }
    }

    /// Clears one set of bits, then enables another.
    pub fn clear_and_set(&mut self, clear: &Self, set: &Self) {
        self.clear_flags(clear);
        self.set_flags(set);
    }

    /// Tests required-set and required-clear masks.
    #[must_use]
    pub fn test_set_and_clear(&self, must_be_set: &Self, must_be_clear: &Self) -> bool {
        self.test_for_all(must_be_set) && self.test_for_none(must_be_clear)
    }

    /// Returns the low 32 bits as an unsigned integer, matching `toUnsignedInt`.
    #[must_use]
    pub fn to_unsigned_int(&self) -> u32 {
        let low_word = self.words.first().copied().unwrap_or(0) & u64::from(u32::MAX);
        u32::try_from(low_word).unwrap_or_default()
    }

    /// Returns the canonical uppercase hexadecimal representation.
    #[must_use]
    pub fn to_hex_string(&self) -> String {
        if self.words.is_empty() || self.none() {
            return "0".to_string();
        }
        let highest = self.words.iter().rposition(|word| *word != 0).unwrap_or(0);
        let mut output = format!("{:X}", self.words[highest]);
        for word in self.words[..highest].iter().rev() {
            let _ = write!(output, "{word:016X}");
        }
        output
    }

    /// Returns the name for a bit, when present in the supplied name table.
    #[must_use]
    pub fn bit_name<'a>(index: usize, names: &'a [&'a str]) -> Option<&'a str> {
        (index < N).then(|| names.get(index).copied()).flatten()
    }

    /// Returns the name of an enabled bit.
    #[must_use]
    pub fn bit_name_if_set<'a>(&self, index: usize, names: &'a [&'a str]) -> Option<&'a str> {
        self.test(index)
            .then(|| Self::bit_name(index, names))
            .flatten()
    }

    /// Looks up a bit name without regard to ASCII case.
    #[must_use]
    pub fn single_bit_from_name(name: &str, names: &[&str]) -> Option<usize> {
        names
            .iter()
            .position(|candidate| candidate.eq_ignore_ascii_case(name))
            .filter(|index| *index < N)
    }

    /// Enables the bit matching a name; returns false when the name is unknown.
    pub fn set_bit_by_name(&mut self, name: &str, names: &[&str]) -> bool {
        Self::single_bit_from_name(name, names).is_some_and(|index| self.set(index, true))
    }

    /// Builds the comma/newline-separated description used by the retail UI.
    #[must_use]
    pub fn build_description(&self, names: &[&str]) -> String {
        let mut output = String::new();
        for index in 0..N {
            if let Some(name) = self.bit_name_if_set(index, names) {
                output.push_str(name);
                output.push_str(",\n");
            }
        }
        output
    }

    fn clear_unused_bits(&mut self) {
        if N % 64 != 0 {
            if let Some(last) = self.words.last_mut() {
                *last &= (1_u64 << (N % 64)) - 1;
            }
        }
    }
}

impl<const N: usize> BitOr for BitFlags<N> {
    type Output = Self;
    fn bitor(mut self, rhs: Self) -> Self::Output {
        self.set_flags(&rhs);
        self
    }
}
impl<const N: usize> BitAnd for BitFlags<N> {
    type Output = Self;
    fn bitand(mut self, rhs: Self) -> Self::Output {
        for (word, other) in self.words.iter_mut().zip(rhs.words) {
            *word &= other;
        }
        self
    }
}
impl<const N: usize> Not for BitFlags<N> {
    type Output = Self;
    fn not(mut self) -> Self::Output {
        self.flip();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::BitFlags;

    #[test]
    fn retail_integer_mask_sets_only_low_32_bits() {
        let flags = BitFlags::<64>::from_mask(0x8000_0001);
        assert!(flags.test(0));
        assert!(flags.test(31));
        assert!(!flags.test(32));
        assert_eq!(flags.count(), 2);
    }

    #[test]
    fn flags_cover_cross_word_boundaries_and_mask_unused_bits() {
        let mut flags = BitFlags::<70>::all_set();
        assert_eq!(flags.count(), 70);
        assert!(flags.test(69));
        assert!(!flags.test(70));
        flags.set(69, false);
        assert_eq!(flags.count(), 69);
    }

    #[test]
    fn intersections_clear_and_name_lookup_match_retail_contract() {
        const NAMES: &[&str] = &["ALPHA", "BRAVO", "CHARLIE"];
        let mut flags = BitFlags::<3>::from_indices([0, 2]);
        let mask = BitFlags::<3>::from_indices([2]);
        assert!(flags.test_for_all(&mask));
        assert_eq!(flags.count_intersection(&mask), 1);
        assert!(flags.set_bit_by_name("bravo", NAMES));
        assert_eq!(flags.build_description(NAMES), "ALPHA,\nBRAVO,\nCHARLIE,\n");
        flags.clear_flags(&mask);
        assert_eq!(flags.to_hex_string(), "3");
    }
}
