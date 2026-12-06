//! Ported from: Core/GameEngine/Include/GameClient/IMEManager.h and Core/GameEngine/Source/GameClient/GUI/IMEManager.cpp.
//! Typed IME events forwarded from winit. Composition state itself is
//! Phase 3.2 work (upstream `IMEManager`); this module only carries the
//! events across the platform boundary so handlers can observe them.

use winit::event::Ime;

/// Platform IME event, mirroring winit's four IME notifications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformImeEvent {
    /// IME was enabled for the window.
    Enabled,
    /// IME was disabled for the window.
    Disabled,
    /// Composing (preedit) text changed, with an optional byte-range
    /// cursor inside it. Forwarded verbatim; no composition state is
    /// kept here (Phase 3.2).
    Preedit {
        /// The preedit string (empty when cleared).
        text: String,
        /// Byte-indexed cursor `(start, end)`, when shown.
        cursor: Option<(usize, usize)>,
    },
    /// Composing text was committed for insertion.
    Commit(String),
}

impl From<&Ime> for PlatformImeEvent {
    fn from(ime: &Ime) -> Self {
        match ime {
            Ime::Enabled => Self::Enabled,
            Ime::Disabled => Self::Disabled,
            Ime::Preedit(text, cursor) => Self::Preedit {
                text: text.clone(),
                cursor: *cursor,
            },
            Ime::Commit(text) => Self::Commit(text.clone()),
        }
    }
}

impl From<Ime> for PlatformImeEvent {
    fn from(ime: Ime) -> Self {
        match ime {
            Ime::Enabled => Self::Enabled,
            Ime::Disabled => Self::Disabled,
            Ime::Preedit(text, cursor) => Self::Preedit { text, cursor },
            Ime::Commit(text) => Self::Commit(text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winit_ime_events_map_to_platform_events() {
        assert_eq!(PlatformImeEvent::from(&Ime::Enabled), PlatformImeEvent::Enabled);
        assert_eq!(
            PlatformImeEvent::from(&Ime::Disabled),
            PlatformImeEvent::Disabled
        );
        assert_eq!(
            PlatformImeEvent::from(&Ime::Preedit("かな".to_owned(), Some((0, 3)))),
            PlatformImeEvent::Preedit {
                text: "かな".to_owned(),
                cursor: Some((0, 3))
            }
        );
        assert_eq!(
            PlatformImeEvent::from(Ime::Preedit(String::new(), None)),
            PlatformImeEvent::Preedit {
                text: String::new(),
                cursor: None
            }
        );
        assert_eq!(
            PlatformImeEvent::from(Ime::Commit("確定".to_owned())),
            PlatformImeEvent::Commit("確定".to_owned())
        );
    }
}
