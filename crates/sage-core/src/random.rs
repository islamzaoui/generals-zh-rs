//! Replay-compatible game RNG streams.
//!
//! Ported from: Core/GameEngine/Source/Common/RandomValue.cpp and
//! Core/GameEngine/Include/Common/RandomValue.h. The six-word carry chain
//! intentionally mirrors the original unsigned 32-bit operations.

use crate::crc32::Crc32;

const SEED_OFFSETS: [u32; 6] = [
    0xF22D_0E56,
    0x8831_26E9,
    0xC624_DD2F,
    0x0702_C49C,
    0x9E35_3F7D,
    0x6FDF_3B64,
];
const UINT_MAX_AS_F32: f32 = 4_294_967_296.0;
const RANDOM_REAL_SCALE: f32 = 1.0_f32 / UINT_MAX_AS_F32;

// Preserve the bit reinterpretation used by the original unsigned 32-bit range arithmetic.
#[inline]
fn signed_bits_as_unsigned(value: i32) -> u32 {
    u32::from_ne_bytes(value.to_ne_bytes())
}

#[inline]
fn unsigned_bits_as_signed(value: u32) -> i32 {
    i32::from_ne_bytes(value.to_ne_bytes())
}

#[inline]
fn inclusive_range_width(low: i32, high: i32) -> u32 {
    signed_bits_as_unsigned(high)
        .wrapping_sub(signed_bits_as_unsigned(low))
        .wrapping_add(1)
}

#[inline]
fn add_unsigned_offset(low: i32, offset: u32) -> i32 {
    low.wrapping_add(unsigned_bits_as_signed(offset))
}

// The retail algorithm rounds each raw u32 to f32 before scaling; retain that behavior.
#[inline]
fn random_value_as_f32(value: u32) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    {
        value as f32
    }
}

/// Independent random stream used by audio, presentation, and simulation code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RandomStream {
    /// Sound and audio variation; never affects deterministic simulation state.
    Audio,
    /// Client-only effects and presentation.
    Client,
    /// Gameplay state; must remain deterministic for lockstep and replay parity.
    Logic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StreamState([u32; 6]);

impl StreamState {
    fn seeded(seed: u32) -> Self {
        let words = SEED_OFFSETS.map(|offset| seed.wrapping_add(offset));
        Self(words)
    }

    fn next(&mut self) -> u32 {
        let mut carry = 0_u32;
        let mut value = add_with_carry(self.0[5], self.0[4], carry);
        self.0[4] = value.0;
        carry = value.1;

        value = add_with_carry(value.0, self.0[3], carry);
        self.0[3] = value.0;
        carry = value.1;

        value = add_with_carry(value.0, self.0[2], carry);
        self.0[2] = value.0;
        carry = value.1;

        value = add_with_carry(value.0, self.0[1], carry);
        self.0[1] = value.0;
        carry = value.1;

        value = add_with_carry(value.0, self.0[0], carry);
        self.0[0] = value.0;

        self.0[5] = self.0[5].wrapping_add(1);
        if self.0[5] == 0 {
            self.0[4] = self.0[4].wrapping_add(1);
            if self.0[4] == 0 {
                self.0[3] = self.0[3].wrapping_add(1);
                if self.0[3] == 0 {
                    self.0[2] = self.0[2].wrapping_add(1);
                    if self.0[2] == 0 {
                        self.0[1] = self.0[1].wrapping_add(1);
                        if self.0[1] == 0 {
                            self.0[0] = self.0[0].wrapping_add(1);
                            value.0 = value.0.wrapping_add(1);
                        }
                    }
                }
            }
        }
        value.0
    }
}

fn add_with_carry(a: u32, b: u32, carry: u32) -> (u32, u32) {
    let (partial, carry_a) = a.overflowing_add(b);
    let (sum, carry_b) = partial.overflowing_add(carry);
    (sum, u32::from(carry_a || carry_b))
}

/// Three independent random streams and the seed used to initialize them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameRandom {
    base_seed: u32,
    audio: StreamState,
    client: StreamState,
    logic: StreamState,
}

impl Default for GameRandom {
    fn default() -> Self {
        Self::new(0)
    }
}

impl GameRandom {
    /// Creates all three streams using the exact seed expansion from the game.
    #[must_use]
    pub fn new(seed: u32) -> Self {
        let state = StreamState::seeded(seed);
        Self {
            base_seed: seed,
            audio: state,
            client: state,
            logic: state,
        }
    }

    /// Reinitializes all streams from a replay/session seed.
    pub fn init(&mut self, seed: u32) {
        *self = Self::new(seed);
    }

    /// Returns the base logic seed stored in replay metadata.
    #[must_use]
    pub const fn logic_seed(&self) -> u32 {
        self.base_seed
    }

    /// Returns the current six-word logic state.
    #[must_use]
    pub const fn logic_state(&self) -> [u32; 6] {
        self.logic.0
    }

    /// Restores a previously captured six-word logic state.
    pub fn restore_logic_state(&mut self, state: [u32; 6]) {
        self.logic = StreamState(state);
    }

    /// Restores the logic stream from a base replay seed.
    pub fn reset_logic_stream(&mut self) {
        self.logic = StreamState::seeded(self.base_seed);
    }

    /// Returns the CRC of the current logic state as little-endian words.
    #[must_use]
    pub fn logic_seed_crc(&self) -> u32 {
        let mut crc = Crc32::new();
        for word in self.logic.0 {
            crc.update(&word.to_le_bytes());
        }
        crc.finalize()
    }

    /// Advances and returns the next raw unsigned value from the selected stream.
    pub fn next_u32(&mut self, stream: RandomStream) -> u32 {
        match stream {
            RandomStream::Audio => self.audio.next(),
            RandomStream::Client => self.client.next(),
            RandomStream::Logic => self.logic.next(),
        }
    }

    /// Returns an inclusive logic integer range using the retail modulo mapping.
    ///
    /// The modulo mapping (rather than rejection sampling) is preserved because
    /// changing it changes replay and multiplayer outcomes.
    pub fn logic_int(&mut self, low: i32, high: i32) -> i32 {
        let delta = inclusive_range_width(low, high);
        if delta == 0 {
            return high;
        }
        add_unsigned_offset(low, self.next_u32(RandomStream::Logic) % delta)
    }

    /// Returns an inclusive client integer range; no RNG state is consumed when low >= high.
    pub fn client_int(&mut self, low: i32, high: i32) -> i32 {
        if low >= high {
            return high;
        }
        let delta = inclusive_range_width(low, high);
        add_unsigned_offset(low, self.next_u32(RandomStream::Client) % delta)
    }

    /// Returns an inclusive audio integer range; no RNG state is consumed when low >= high.
    pub fn audio_int(&mut self, low: i32, high: i32) -> i32 {
        if low >= high {
            return high;
        }
        let delta = inclusive_range_width(low, high);
        add_unsigned_offset(low, self.next_u32(RandomStream::Audio) % delta)
    }

    /// Returns a logic float in the half-open interval [low, high), matching the original scale.
    pub fn logic_real(&mut self, low: f32, high: f32) -> f32 {
        let delta = high - low;
        if delta <= 0.0 {
            return high;
        }
        ((random_value_as_f32(self.next_u32(RandomStream::Logic)) * RANDOM_REAL_SCALE) * delta)
            + low
    }

    /// Returns a client float; no RNG state is consumed when low >= high.
    pub fn client_real(&mut self, low: f32, high: f32) -> f32 {
        if low >= high {
            return high;
        }
        ((random_value_as_f32(self.next_u32(RandomStream::Client)) * RANDOM_REAL_SCALE)
            * (high - low))
            + low
    }

    /// Returns an audio float; no RNG state is consumed when low >= high.
    pub fn audio_real(&mut self, low: f32, high: f32) -> f32 {
        if low >= high {
            return high;
        }
        ((random_value_as_f32(self.next_u32(RandomStream::Audio)) * RANDOM_REAL_SCALE)
            * (high - low))
            + low
    }

    /// Peeks at the next logic integer without advancing the live logic stream.
    #[must_use]
    pub fn logic_int_unchanged(&self, low: i32, high: i32) -> i32 {
        let mut state = self.logic;
        let delta = inclusive_range_width(low, high);
        if delta == 0 {
            return high;
        }
        add_unsigned_offset(low, state.next() % delta)
    }

    /// Peeks at the next logic float without advancing the live logic stream.
    #[must_use]
    pub fn logic_real_unchanged(&self, low: f32, high: f32) -> f32 {
        let delta = high - low;
        if delta <= 0.0 {
            return high;
        }
        let mut state = self.logic;
        ((random_value_as_f32(state.next()) * RANDOM_REAL_SCALE) * delta) + low
    }
}

#[cfg(test)]
mod tests {
    use super::{GameRandom, RandomStream};

    #[test]
    fn seed_zero_matches_the_pinned_retail_random_sequence() {
        let mut random = GameRandom::new(0);
        assert_eq!(random.logic_seed_crc(), 0x24FB_2593);
        let expected = [
            0x559A_51ED,
            0x274E_A7F5,
            0xE827_F7E0,
            0x76B6_5632,
            0x7F1B_3FEB,
        ];
        for value in expected {
            assert_eq!(random.next_u32(RandomStream::Logic), value);
        }
        let snapshot = random.logic_state();
        let next = random.next_u32(RandomStream::Logic);
        random.restore_logic_state(snapshot);
        assert_eq!(random.next_u32(RandomStream::Logic), next);
    }

    #[test]
    fn seed_expansion_and_logic_stream_are_reproducible() {
        let mut left = GameRandom::new(0x1234_5678);
        let mut right = GameRandom::new(0x1234_5678);
        for _ in 0..128 {
            assert_eq!(
                left.next_u32(RandomStream::Logic),
                right.next_u32(RandomStream::Logic)
            );
        }
        assert_eq!(left.logic_state(), right.logic_state());
        assert_eq!(left.logic_seed_crc(), right.logic_seed_crc());
    }

    #[test]
    fn streams_are_independent_and_seed_crc_changes_with_state() {
        let mut random = GameRandom::new(7);
        let before = random.logic_seed_crc();
        let _ = random.next_u32(RandomStream::Audio);
        let _ = random.next_u32(RandomStream::Client);
        assert_eq!(random.logic_seed_crc(), before);
        let _ = random.next_u32(RandomStream::Logic);
        assert_ne!(random.logic_seed_crc(), before);
    }

    #[test]
    fn inclusive_ranges_and_peeks_preserve_expected_state() {
        let mut random = GameRandom::new(123);
        let before = random.logic_state();
        let peek = random.logic_int_unchanged(-10, 10);
        assert_eq!(random.logic_state(), before);
        assert!((-10..=10).contains(&peek));
        assert_eq!(random.logic_int(4, 4), 4);
    }

    #[test]
    fn inverted_client_range_does_not_consume_state() {
        let mut random = GameRandom::new(10);
        let before = random.next_u32(RandomStream::Client);
        let mut second = GameRandom::new(10);
        assert_eq!(second.client_int(3, 1), 1);
        assert_eq!(second.next_u32(RandomStream::Client), before);
    }
}
