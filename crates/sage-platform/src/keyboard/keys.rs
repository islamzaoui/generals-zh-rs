//! Physical key identities mirroring upstream `KeyDefType`.
//!
//! Ported from: GeneralsMD/Code/GameEngine/Include/GameClient/KeyDefs.h.
//! The mapping from winit physical key codes lives here so
//! `KeyboardState` (keyboard.rs) stays focused on state transitions.

use winit::keyboard::{KeyCode, PhysicalKey};

/// Physical key identity, mirroring upstream `KeyDefType` (KeyDefs.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlatformKey {
    /// Keypad 0 (`KEY_KP0`).
    Kp0,
    /// Keypad 1 (`KEY_KP1`).
    Kp1,
    /// Keypad 2 (`KEY_KP2`).
    Kp2,
    /// Keypad 3 (`KEY_KP3`).
    Kp3,
    /// Keypad 4 (`KEY_KP4`).
    Kp4,
    /// Keypad 5 (`KEY_KP5`).
    Kp5,
    /// Keypad 6 (`KEY_KP6`).
    Kp6,
    /// Keypad 7 (`KEY_KP7`).
    Kp7,
    /// Keypad 8 (`KEY_KP8`).
    Kp8,
    /// Keypad 9 (`KEY_KP9`).
    Kp9,
    /// Keypad decimal (`KEY_KPDEL`).
    KpDel,
    /// Keypad `*` (`KEY_KPSTAR`).
    KpStar,
    /// Keypad `-` (`KEY_KPMINUS`).
    KpMinus,
    /// Keypad `+` (`KEY_KPPLUS`).
    KpPlus,
    /// Escape (`KEY_ESC`).
    Escape,
    /// Backspace (`KEY_BACKSPACE`).
    Backspace,
    /// Enter (`KEY_ENTER`).
    Enter,
    /// Space (`KEY_SPACE`).
    Space,
    /// Tab (`KEY_TAB`).
    Tab,
    /// F1 (`KEY_F1`).
    F1,
    /// F2 (`KEY_F2`).
    F2,
    /// F3 (`KEY_F3`).
    F3,
    /// F4 (`KEY_F4`).
    F4,
    /// F5 (`KEY_F5`).
    F5,
    /// F6 (`KEY_F6`).
    F6,
    /// F7 (`KEY_F7`).
    F7,
    /// F8 (`KEY_F8`).
    F8,
    /// F9 (`KEY_F9`).
    F9,
    /// F10 (`KEY_F10`).
    F10,
    /// F11 (`KEY_F11`).
    F11,
    /// F12 (`KEY_F12`).
    F12,
    /// `A` (`KEY_A`).
    A,
    /// `B` (`KEY_B`).
    B,
    /// `C` (`KEY_C`).
    C,
    /// `D` (`KEY_D`).
    D,
    /// `E` (`KEY_E`).
    E,
    /// `F` (`KEY_F`).
    F,
    /// `G` (`KEY_G`).
    G,
    /// `H` (`KEY_H`).
    H,
    /// `I` (`KEY_I`).
    I,
    /// `J` (`KEY_J`).
    J,
    /// `K` (`KEY_K`).
    K,
    /// `L` (`KEY_L`).
    L,
    /// `M` (`KEY_M`).
    M,
    /// `N` (`KEY_N`).
    N,
    /// `O` (`KEY_O`).
    O,
    /// `P` (`KEY_P`).
    P,
    /// `Q` (`KEY_Q`).
    Q,
    /// `R` (`KEY_R`).
    R,
    /// `S` (`KEY_S`).
    S,
    /// `T` (`KEY_T`).
    T,
    /// `U` (`KEY_U`).
    U,
    /// `V` (`KEY_V`).
    V,
    /// `W` (`KEY_W`).
    W,
    /// `X` (`KEY_X`).
    X,
    /// `Y` (`KEY_Y`).
    Y,
    /// `Z` (`KEY_Z`).
    Z,
    /// `1` (`KEY_1`).
    Digit1,
    /// `2` (`KEY_2`).
    Digit2,
    /// `3` (`KEY_3`).
    Digit3,
    /// `4` (`KEY_4`).
    Digit4,
    /// `5` (`KEY_5`).
    Digit5,
    /// `6` (`KEY_6`).
    Digit6,
    /// `7` (`KEY_7`).
    Digit7,
    /// `8` (`KEY_8`).
    Digit8,
    /// `9` (`KEY_9`).
    Digit9,
    /// `0` (`KEY_0`).
    Digit0,
    /// `-` (`KEY_MINUS`).
    Minus,
    /// `=` (`KEY_EQUAL`).
    Equal,
    /// `[` (`KEY_LBRACKET`).
    LeftBracket,
    /// `]` (`KEY_RBRACKET`).
    RightBracket,
    /// `;` (`KEY_SEMICOLON`).
    Semicolon,
    /// `'` (`KEY_APOSTROPHE`).
    Apostrophe,
    /// `` ` `` (`KEY_TICK`).
    Backquote,
    /// `\` (`KEY_BACKSLASH`).
    Backslash,
    /// `,` (`KEY_COMMA`).
    Comma,
    /// `.` (`KEY_PERIOD`).
    Period,
    /// `/` (`KEY_SLASH`).
    Slash,
    /// Print screen / sysrq (`KEY_SYSREQ`).
    SysReq,
    /// Caps lock (`KEY_CAPS`).
    CapsLock,
    /// Num lock (`KEY_NUM`).
    NumLock,
    /// Scroll lock (`KEY_SCROLL`).
    ScrollLock,
    /// Left control (`KEY_LCTRL`).
    LeftControl,
    /// Left alt (`KEY_LALT`).
    LeftAlt,
    /// Left shift (`KEY_LSHIFT`).
    LeftShift,
    /// Right shift (`KEY_RSHIFT`).
    RightShift,
    /// Up arrow (`KEY_UP`).
    ArrowUp,
    /// Down arrow (`KEY_DOWN`).
    ArrowDown,
    /// Left arrow (`KEY_LEFT`).
    ArrowLeft,
    /// Right arrow (`KEY_RIGHT`).
    ArrowRight,
    /// Right alt (`KEY_RALT`).
    RightAlt,
    /// Right control (`KEY_RCTRL`).
    RightControl,
    /// Home (`KEY_HOME`).
    Home,
    /// End (`KEY_END`).
    End,
    /// Page up (`KEY_PGUP`).
    PageUp,
    /// Page down (`KEY_PGDN`).
    PageDown,
    /// Insert (`KEY_INS`).
    Insert,
    /// Delete (`KEY_DEL`).
    Delete,
    /// Keypad enter (`KEY_KPENTER`).
    KpEnter,
    /// Keypad `/` (`KEY_KPSLASH`).
    KpSlash,
    /// OEM 102 (`KEY_102`, `< > |` on UK/German keyboards).
    Key102,
    /// Kana (`KEY_KANA`).
    Kana,
    /// Convert (`KEY_CONVERT`).
    Convert,
    /// No convert (`KEY_NOCONVERT`).
    NoConvert,
    /// Yen (`KEY_YEN`).
    Yen,
    /// Circumflex (`KEY_CIRCUMFLEX`).
    Circumflex,
    /// Kanji (`KEY_KANJI`).
    Kanji,
    /// Unmapped or platform-specific key.
    Unknown,
}

impl PlatformKey {
    /// Maps a winit physical key code onto a platform key.
    #[must_use]
    #[allow(clippy::too_many_lines, clippy::enum_glob_use)]
    pub fn from_winit(code: KeyCode) -> Self {
        use KeyCode::*;
        match code {
            Numpad0 => Self::Kp0,
            Numpad1 => Self::Kp1,
            Numpad2 => Self::Kp2,
            Numpad3 => Self::Kp3,
            Numpad4 => Self::Kp4,
            Numpad5 => Self::Kp5,
            Numpad6 => Self::Kp6,
            Numpad7 => Self::Kp7,
            Numpad8 => Self::Kp8,
            Numpad9 => Self::Kp9,
            NumpadDecimal => Self::KpDel,
            NumpadMultiply => Self::KpStar,
            NumpadSubtract => Self::KpMinus,
            NumpadAdd => Self::KpPlus,
            Escape => Self::Escape,
            Backspace => Self::Backspace,
            Enter => Self::Enter,
            Space => Self::Space,
            Tab => Self::Tab,
            F1 => Self::F1,
            F2 => Self::F2,
            F3 => Self::F3,
            F4 => Self::F4,
            F5 => Self::F5,
            F6 => Self::F6,
            F7 => Self::F7,
            F8 => Self::F8,
            F9 => Self::F9,
            F10 => Self::F10,
            F11 => Self::F11,
            F12 => Self::F12,
            KeyA => Self::A,
            KeyB => Self::B,
            KeyC => Self::C,
            KeyD => Self::D,
            KeyE => Self::E,
            KeyF => Self::F,
            KeyG => Self::G,
            KeyH => Self::H,
            KeyI => Self::I,
            KeyJ => Self::J,
            KeyK => Self::K,
            KeyL => Self::L,
            KeyM => Self::M,
            KeyN => Self::N,
            KeyO => Self::O,
            KeyP => Self::P,
            KeyQ => Self::Q,
            KeyR => Self::R,
            KeyS => Self::S,
            KeyT => Self::T,
            KeyU => Self::U,
            KeyV => Self::V,
            KeyW => Self::W,
            KeyX => Self::X,
            KeyY => Self::Y,
            KeyZ => Self::Z,
            Digit1 => Self::Digit1,
            Digit2 => Self::Digit2,
            Digit3 => Self::Digit3,
            Digit4 => Self::Digit4,
            Digit5 => Self::Digit5,
            Digit6 => Self::Digit6,
            Digit7 => Self::Digit7,
            Digit8 => Self::Digit8,
            Digit9 => Self::Digit9,
            Digit0 => Self::Digit0,
            Minus => Self::Minus,
            Equal => Self::Equal,
            BracketLeft => Self::LeftBracket,
            BracketRight => Self::RightBracket,
            Semicolon => Self::Semicolon,
            Quote => Self::Apostrophe,
            Backquote => Self::Backquote,
            Backslash => Self::Backslash,
            Comma => Self::Comma,
            Period => Self::Period,
            Slash => Self::Slash,
            PrintScreen => Self::SysReq,
            CapsLock => Self::CapsLock,
            NumLock => Self::NumLock,
            ScrollLock => Self::ScrollLock,
            ControlLeft => Self::LeftControl,
            AltLeft => Self::LeftAlt,
            ShiftLeft => Self::LeftShift,
            ShiftRight => Self::RightShift,
            ArrowUp => Self::ArrowUp,
            ArrowDown => Self::ArrowDown,
            ArrowLeft => Self::ArrowLeft,
            ArrowRight => Self::ArrowRight,
            AltRight => Self::RightAlt,
            ControlRight => Self::RightControl,
            Home => Self::Home,
            End => Self::End,
            PageUp => Self::PageUp,
            PageDown => Self::PageDown,
            Insert => Self::Insert,
            Delete => Self::Delete,
            NumpadEnter => Self::KpEnter,
            NumpadDivide => Self::KpSlash,
            IntlBackslash => Self::Key102,
            _ => Self::Unknown,
        }
    }

    /// Maps a winit physical key; unidentified keys return `None`.
    #[must_use]
    pub fn from_winit_physical(key: PhysicalKey) -> Option<Self> {
        match key {
            PhysicalKey::Code(code) => Some(Self::from_winit(code)),
            PhysicalKey::Unidentified(_) => None,
        }
    }

    /// Whether this is one of the modifier keys `resetKeys` emits ups for.
    #[must_use]
    pub const fn is_modifier(self) -> bool {
        matches!(
            self,
            Self::LeftControl
                | Self::RightControl
                | Self::LeftShift
                | Self::RightShift
                | Self::LeftAlt
                | Self::RightAlt
        )
    }
}

