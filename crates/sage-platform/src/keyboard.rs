//! Ported from: Core/GameEngine/Include/GameClient/Keyboard.h, Core/GameEngine/Source/GameClient/Input/Keyboard.cpp, GeneralsMD/Code/GameEngine/Include/GameClient/KeyDefs.h, and Core/GameEngineDevice/Source/Win32Device/GameClient/Win32DIKeyboard.cpp.
//! Pure keyboard state machine: physical keys, modifiers, caps lock, and
//! upstream key-repeat timing. No display or event loop is required to
//! drive it, which keeps the state transitions unit-testable.

use std::collections::BTreeMap;

use winit::{event::Modifiers, keyboard::ModifiersState};

/// Delay before a held key first repeats, in milliseconds
/// (`Keyboard::KEY_REPEAT_DELAY_MSEC`, 10 frames at 30 FPS).
pub const KEY_REPEAT_DELAY_MS: u64 = 333;
/// Interval between repeats of a held key, in milliseconds
/// (`Keyboard::KEY_REPEAT_INTERVAL_MSEC`, 1 frame at 30 FPS).
pub const KEY_REPEAT_INTERVAL_MS: u64 = 33;

/// `KEY_STATE_*` modifier bits from KeyDefs.h, as used in
/// `KeyboardState::modifier_flags`.
pub const KEY_STATE_LCONTROL: u16 = 0x0004;
/// `KEY_STATE_RCONTROL` (KeyDefs.h).
pub const KEY_STATE_RCONTROL: u16 = 0x0008;
/// `KEY_STATE_LSHIFT` (KeyDefs.h).
pub const KEY_STATE_LSHIFT: u16 = 0x0010;
/// `KEY_STATE_RSHIFT` (KeyDefs.h).
pub const KEY_STATE_RSHIFT: u16 = 0x0020;
/// `KEY_STATE_LALT` (KeyDefs.h).
pub const KEY_STATE_LALT: u16 = 0x0040;
/// `KEY_STATE_RALT` (KeyDefs.h).
pub const KEY_STATE_RALT: u16 = 0x0080;
/// `KEY_STATE_CAPSLOCK` (KeyDefs.h).
pub const KEY_STATE_CAPSLOCK: u16 = 0x0200;

mod keys;

pub use keys::PlatformKey;

/// Outcome of feeding one physical key transition into `KeyboardState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyTransition {
    /// The key went down (it was up before).
    Pressed,
    /// The key went up (it was down before).
    Released,
    /// An OS auto-repeat arrived for an already-down key.
    Repeated,
    /// Nothing changed (release of an up key, or a repeat we synthesize
    /// ourselves rather than trusting the OS to send).
    Ignored,
}

/// Platform keyboard state, mirroring upstream `Keyboard` (`m_keys`,
/// `m_keyStatus`, `m_modifiers`, `m_keyRepeatTimeMsec`).
#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct KeyboardState {
    down: BTreeMap<PlatformKey, u64>,
    left_shift: bool,
    right_shift: bool,
    left_control: bool,
    right_control: bool,
    left_alt: bool,
    right_alt: bool,
    super_key: bool,
    caps_lock: bool,
}

impl KeyboardState {
    /// Creates an empty keyboard state with caps lock off.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies a winit modifiers change (`WindowEvent::ModifiersChanged`).
    ///
    /// winit 0.30 reports aggregate shift/control/alt/super plus per-side
    /// pressed states; caps lock is not part of `Modifiers`, so it is kept
    /// from `set_caps_lock`/physical `CapsLock` presses (upstream reads it
    /// from `GetKeyState(VK_CAPITAL)` in `getCapsState` instead).
    pub fn apply_winit_modifiers(&mut self, modifiers: &Modifiers) {
        let state = modifiers.state();
        self.apply_modifiers_state(state);
        if state.shift_key() {
            if matches!(
                modifiers.lshift_state(),
                winit::keyboard::ModifiersKeyState::Pressed
            ) {
                self.left_shift = true;
            }
            if matches!(
                modifiers.rshift_state(),
                winit::keyboard::ModifiersKeyState::Pressed
            ) {
                self.right_shift = true;
            }
        }
    }

    /// Applies aggregate modifier booleans (the scriptable form of
    /// `apply_winit_modifiers`, also used by tests).
    pub fn apply_modifiers_state(&mut self, state: ModifiersState) {
        self.left_shift = state.shift_key() && (self.left_shift || !self.right_shift);
        self.right_shift = state.shift_key() && (self.right_shift || !self.left_shift);
        self.left_control = state.control_key();
        self.right_control = state.control_key();
        self.left_alt = state.alt_key();
        self.right_alt = state.alt_key();
        self.super_key = state.super_key();
    }

    /// Sets the caps-lock toggle state directly.
    pub fn set_caps_lock(&mut self, caps_lock: bool) {
        self.caps_lock = caps_lock;
    }

    /// Returns whether caps lock is on (`getCapsState`).
    #[must_use]
    pub const fn caps_lock(&self) -> bool {
        self.caps_lock
    }

    /// Returns whether either shift is held (`isShift`).
    #[must_use]
    pub const fn is_shift(&self) -> bool {
        self.left_shift || self.right_shift
    }

    /// Returns whether either control is held (`isCtrl`).
    #[must_use]
    pub const fn is_control(&self) -> bool {
        self.left_control || self.right_control
    }

    /// Returns whether either alt is held (`isAlt`).
    #[must_use]
    pub const fn is_alt(&self) -> bool {
        self.left_alt || self.right_alt
    }

    /// Returns whether the super/command key is held.
    #[must_use]
    pub const fn is_super(&self) -> bool {
        self.super_key
    }

    /// Uppercase state for text translation: shift or caps lock, matching
    /// upstream `getPrintableKey`'s shift/caps branch.
    #[must_use]
    pub const fn uppercase(&self) -> bool {
        self.is_shift() || self.caps_lock
    }

    /// Modifier bits in upstream `KEY_STATE_*` form.
    #[must_use]
    pub const fn modifier_flags(&self) -> u16 {
        let mut flags = 0u16;
        if self.left_control {
            flags |= KEY_STATE_LCONTROL;
        }
        if self.right_control {
            flags |= KEY_STATE_RCONTROL;
        }
        if self.left_shift {
            flags |= KEY_STATE_LSHIFT;
        }
        if self.right_shift {
            flags |= KEY_STATE_RSHIFT;
        }
        if self.left_alt {
            flags |= KEY_STATE_LALT;
        }
        if self.right_alt {
            flags |= KEY_STATE_RALT;
        }
        if self.caps_lock {
            flags |= KEY_STATE_CAPSLOCK;
        }
        flags
    }

    /// Returns whether a key is currently down.
    #[must_use]
    pub fn is_down(&self, key: PlatformKey) -> bool {
        self.down.contains_key(&key)
    }

    /// Feeds one physical key transition at `now_ms` (monotonic millis).
    ///
    /// A fresh press schedules its first repeat after
    /// `KEY_REPEAT_DELAY_MS`; side-specific modifiers update the modifier
    /// flags, and a fresh `CapsLock` press toggles caps lock. OS repeats
    /// (`repeat == true`) for a down key report `Repeated` and do not
    /// restart the delay.
    pub fn key_event(&mut self, key: PlatformKey, pressed: bool, now_ms: u64, repeat: bool) -> KeyTransition {
        if pressed {
            self.set_side_modifier(key, true);
            if self.down.contains_key(&key) {
                return if repeat {
                    KeyTransition::Repeated
                } else {
                    KeyTransition::Ignored
                };
            }
            self.down.insert(key, now_ms.saturating_add(KEY_REPEAT_DELAY_MS));
            if key == PlatformKey::CapsLock {
                self.caps_lock = !self.caps_lock;
            }
            KeyTransition::Pressed
        } else {
            self.set_side_modifier(key, false);
            if self.down.remove(&key).is_some() {
                KeyTransition::Released
            } else {
                KeyTransition::Ignored
            }
        }
    }

    fn set_side_modifier(&mut self, key: PlatformKey, pressed: bool) {
        match key {
            PlatformKey::LeftShift => self.left_shift = pressed,
            PlatformKey::RightShift => self.right_shift = pressed,
            PlatformKey::LeftControl => self.left_control = pressed,
            PlatformKey::RightControl => self.right_control = pressed,
            PlatformKey::LeftAlt => self.left_alt = pressed,
            PlatformKey::RightAlt => self.right_alt = pressed,
            _ => {}
        }
    }

    /// Polls for a synthesized repeat at `now_ms`, mirroring upstream
    /// `checkKeyRepeat`: at most one key repeats per call (the first down
    /// key whose delay elapsed, in key order); every other down key is
    /// delayed by a further `KEY_REPEAT_DELAY_MS` and the repeating key
    /// repeats again after `KEY_REPEAT_INTERVAL_MS`.
    pub fn poll_repeat(&mut self, now_ms: u64) -> Option<PlatformKey> {
        let due = self
            .down
            .iter()
            .find(|(_, next_repeat)| **next_repeat <= now_ms)
            .map(|(key, _)| *key)?;
        for (key, next_repeat) in &mut self.down {
            *next_repeat = if *key == due {
                now_ms.saturating_add(KEY_REPEAT_INTERVAL_MS)
            } else {
                now_ms.saturating_add(KEY_REPEAT_DELAY_MS)
            };
        }
        Some(due)
    }

    /// Resets all key state (`resetKeys`, called on focus loss).
    ///
    /// Modifier flags are cleared except caps lock, which is re-read from
    /// the retained toggle. Returns the modifier keys that were down so
    /// the caller can synthesize their key-ups, as upstream
    /// `emitModifierKeyUps` does.
    pub fn reset_keys(&mut self) -> Vec<PlatformKey> {
        let released_modifiers: Vec<PlatformKey> = self
            .down
            .keys()
            .filter(|key| key.is_modifier())
            .copied()
            .collect();
        self.down.clear();
        self.left_shift = false;
        self.right_shift = false;
        self.left_control = false;
        self.right_control = false;
        self.left_alt = false;
        self.right_alt = false;
        self.super_key = false;
        released_modifiers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_schedules_repeat_after_delay_then_interval() {
        let mut kb = KeyboardState::new();
        assert_eq!(kb.key_event(PlatformKey::A, true, 1_000, false), KeyTransition::Pressed);
        assert!(kb.is_down(PlatformKey::A));
        assert_eq!(kb.poll_repeat(1_332), None);
        assert_eq!(kb.poll_repeat(1_333), Some(PlatformKey::A));
        assert_eq!(kb.poll_repeat(1_365), None);
        assert_eq!(kb.poll_repeat(1_366), Some(PlatformKey::A));
        assert_eq!(kb.key_event(PlatformKey::A, false, 1_400, false), KeyTransition::Released);
        assert_eq!(kb.poll_repeat(5_000), None);
    }

    #[test]
    fn repeat_poll_emits_at_most_one_key_and_delays_the_rest() {
        let mut kb = KeyboardState::new();
        kb.key_event(PlatformKey::B, true, 0, false);
        kb.key_event(PlatformKey::A, true, 0, false);
        // Both are due at 333; upstream emits one (first in key order) and
        // re-delays every other key by a further delay on every emission.
        assert_eq!(kb.poll_repeat(333), Some(PlatformKey::A));
        assert_eq!(kb.poll_repeat(334), None);
        assert_eq!(kb.poll_repeat(366), Some(PlatformKey::A));
        // Once A is released, B's repeatedly deferred repeat finally fires.
        kb.key_event(PlatformKey::A, false, 400, false);
        assert_eq!(kb.poll_repeat(699), Some(PlatformKey::B));
    }

    #[test]
    fn os_repeat_does_not_restart_the_delay() {
        let mut kb = KeyboardState::new();
        kb.key_event(PlatformKey::Space, true, 0, false);
        assert_eq!(kb.key_event(PlatformKey::Space, true, 10, true), KeyTransition::Repeated);
        assert_eq!(kb.poll_repeat(333), Some(PlatformKey::Space));
    }

    #[test]
    fn modifiers_and_caps_lock_track_together() {
        let mut kb = KeyboardState::new();
        assert!(!kb.uppercase());
        kb.key_event(PlatformKey::LeftShift, true, 0, false);
        assert!(kb.is_shift());
        assert!(kb.uppercase());
        assert_eq!(kb.modifier_flags() & KEY_STATE_LSHIFT, KEY_STATE_LSHIFT);

        kb.key_event(PlatformKey::LeftShift, false, 10, false);
        assert!(!kb.is_shift());

        kb.key_event(PlatformKey::CapsLock, true, 20, false);
        kb.key_event(PlatformKey::CapsLock, false, 30, false);
        assert!(kb.caps_lock());
        assert!(kb.uppercase());
        assert_eq!(kb.modifier_flags() & KEY_STATE_CAPSLOCK, KEY_STATE_CAPSLOCK);
        // A second fresh press (not an OS repeat) toggles it back off.
        kb.key_event(PlatformKey::CapsLock, true, 40, false);
        assert!(!kb.caps_lock());
    }

    #[test]
    fn winit_modifiers_state_updates_aggregate_flags() {
        let mut kb = KeyboardState::new();
        kb.apply_modifiers_state(ModifiersState::SHIFT | ModifiersState::CONTROL);
        assert!(kb.is_shift());
        assert!(kb.is_control());
        assert!(!kb.is_alt());
        kb.apply_modifiers_state(ModifiersState::empty());
        assert!(!kb.is_shift());
        assert!(!kb.is_control());
    }

    #[test]
    fn reset_keys_clears_state_but_keeps_caps_lock() {
        let mut kb = KeyboardState::new();
        kb.key_event(PlatformKey::LeftControl, true, 0, false);
        kb.key_event(PlatformKey::A, true, 0, false);
        kb.key_event(PlatformKey::CapsLock, true, 0, false);
        let released = kb.reset_keys();
        assert_eq!(released, [PlatformKey::LeftControl]);
        assert!(!kb.is_down(PlatformKey::A));
        assert!(!kb.is_control());
        assert!(kb.caps_lock());
        assert_eq!(kb.poll_repeat(10_000), None);
    }

    #[test]
    fn winit_key_codes_map_to_platform_keys() {
        use winit::keyboard::{KeyCode, PhysicalKey};
        assert_eq!(PlatformKey::from_winit(KeyCode::KeyA), PlatformKey::A);
        assert_eq!(PlatformKey::from_winit(KeyCode::ShiftLeft), PlatformKey::LeftShift);
        assert_eq!(PlatformKey::from_winit(KeyCode::NumpadEnter), PlatformKey::KpEnter);
        assert_eq!(
            PlatformKey::from_winit_physical(PhysicalKey::Code(KeyCode::CapsLock)),
            Some(PlatformKey::CapsLock)
        );
        assert_eq!(
            PlatformKey::from_winit_physical(PhysicalKey::Unidentified(
                winit::keyboard::NativeKeyCode::Unidentified
            )),
            None
        );
    }
}
