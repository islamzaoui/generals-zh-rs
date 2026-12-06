//! Ported from: Core/GameEngineDevice/Source/Win32Device/Common/Win32GameEngine.cpp, GeneralsMD/Code/GameEngine/Include/Common/OSDisplay.h, and GeneralsMD/Code/GameEngine/Include/Common/GameEngine.h.
//! OS services: modal warning boxes (`displayWarningBox`) and keeping the
//! display/system awake (`setBusyState`). The flag translations are pure
//! and unit-tested; the only `unsafe` FFI is the two Win32 calls in the
//! `windows_ffi` module, kept deliberately isolated.

#[cfg(not(windows))]
use tracing::{debug, warn};

/// `OSDBT_OK` (OSDisplay.h).
pub const OSDBT_OK: u32 = 0x0000_0001;
/// `OSDBT_CANCEL` (OSDisplay.h).
pub const OSDBT_CANCEL: u32 = 0x0000_0002;
/// `OSDBT_ERROR` (OSDisplay.h): no text manager / no implementation.
pub const OSDBT_ERROR: u32 = 0x8000_0000;

/// Button flags for a warning box, mirroring upstream `buttonFlags`
/// (`OSDBT_OK`, `OSDBT_CANCEL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WarningButtons(pub u32);

impl WarningButtons {
    /// `OSDBT_OK`.
    pub const OK: Self = Self(OSDBT_OK);
    /// `OSDBT_CANCEL`.
    pub const CANCEL: Self = Self(OSDBT_CANCEL);

    /// Returns true when the flag bit is set.
    #[must_use]
    pub const fn contains(self, flag: Self) -> bool {
        self.0 & flag.0 != 0
    }
}

impl std::ops::BitOr for WarningButtons {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Other flags for a warning box, mirroring `OSDisplayOtherFlags`
/// (OSDisplay.h) exactly — including upstream's overlapping icon values
/// (`OSDOF_ERRORICON = 0x11`, `OSDOF_STOPICON = 0x12`), which the flag
/// translation below consumes with the same bit tests as upstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WarningOtherFlags(pub u32);

impl WarningOtherFlags {
    /// `OSDOF_SYSTEMMODAL`.
    pub const SYSTEM_MODAL: Self = Self(0x0000_0001);
    /// `OSDOF_APPLICATIONMODAL`.
    pub const APPLICATION_MODAL: Self = Self(0x0000_0002);
    /// `OSDOF_TASKMODAL`.
    pub const TASK_MODAL: Self = Self(0x0000_0004);
    /// `OSDOF_EXCLAMATIONICON`.
    pub const EXCLAMATION_ICON: Self = Self(0x0000_0008);
    /// `OSDOF_INFORMATIONICON`.
    pub const INFORMATION_ICON: Self = Self(0x0000_0010);
    /// `OSDOF_ERRORICON`.
    pub const ERROR_ICON: Self = Self(0x0000_0011);
    /// `OSDOF_STOPICON`.
    pub const STOP_ICON: Self = Self(0x0000_0012);

    /// Returns true when every bit of `flag` in the upstream sense is
    /// present (`BitIsSet` against the raw constant).
    #[must_use]
    pub const fn contains(self, flag: Self) -> bool {
        self.0 & flag.0 != 0
    }
}

impl std::ops::BitOr for WarningOtherFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// Result of a warning box, mirroring `OSDisplayButtonType` (OSDisplay.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningBoxResult {
    /// The OK button was chosen (`OSDBT_OK`).
    Ok,
    /// Anything else (upstream maps every non-IDOK result to cancel).
    Cancel,
    /// No implementation/text available (`OSDBT_ERROR`).
    Error,
}

impl WarningBoxResult {
    /// The raw `OSDisplayButtonType` value.
    #[must_use]
    pub const fn raw(self) -> u32 {
        match self {
            Self::Ok => OSDBT_OK,
            Self::Cancel => OSDBT_CANCEL,
            Self::Error => OSDBT_ERROR,
        }
    }

    /// Converts a raw `OSDisplayButtonType` value back.
    #[must_use]
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            OSDBT_OK => Self::Ok,
            OSDBT_ERROR => Self::Error,
            _ => Self::Cancel,
        }
    }
}

// Win32 MessageBox flags (winuser.h), as produced by upstream
// `RTSFlagsToOSFlags`.
const MB_OK: u32 = 0x0000_0000;
const MB_OKCANCEL: u32 = 0x0000_0001;
const MB_SYSTEMMODAL: u32 = 0x0000_1000;
const MB_APPLMODAL: u32 = 0x0000_0000;
const MB_TASKMODAL: u32 = 0x0000_2000;
const MB_ICONERROR: u32 = 0x0000_0010;
const MB_ICONEXCLAMATION: u32 = 0x0000_0030;
const MB_ICONINFORMATION: u32 = 0x0000_0040;
const MB_ICONSTOP: u32 = MB_ICONERROR;

// Win32 execution-state flags (winbase.h), as combined by upstream
// `Win32GameEngine::setBusyState`.
const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
const ES_CONTINUOUS: u32 = 0x8000_0000;

/// Translates upstream RTS warning-box flags to Win32 `MessageBox` flags,
/// exactly as `RTSFlagsToOSFlags` does: each known button/other bit ORs in
/// its OS counterpart, checked in the same order.
#[must_use]
pub fn rts_flags_to_os_flags(buttons: WarningButtons, other: WarningOtherFlags) -> u32 {
    let mut flags = 0u32;
    if buttons.contains(WarningButtons::OK) {
        flags |= MB_OK;
    }
    if buttons.contains(WarningButtons::CANCEL) {
        flags |= MB_OKCANCEL;
    }
    if other.contains(WarningOtherFlags::SYSTEM_MODAL) {
        flags |= MB_SYSTEMMODAL;
    }
    if other.contains(WarningOtherFlags::APPLICATION_MODAL) {
        flags |= MB_APPLMODAL;
    }
    if other.contains(WarningOtherFlags::TASK_MODAL) {
        flags |= MB_TASKMODAL;
    }
    if other.contains(WarningOtherFlags::EXCLAMATION_ICON) {
        flags |= MB_ICONEXCLAMATION;
    }
    if other.contains(WarningOtherFlags::INFORMATION_ICON) {
        flags |= MB_ICONINFORMATION;
    }
    if other.contains(WarningOtherFlags::ERROR_ICON) {
        flags |= MB_ICONERROR;
    }
    if other.contains(WarningOtherFlags::STOP_ICON) {
        flags |= MB_ICONSTOP;
    }
    flags
}

/// Computes the `SetThreadExecutionState` flags for a busy request:
/// always `ES_CONTINUOUS`, plus the display/system-required bits.
#[must_use]
pub const fn busy_state_flags(busy_display: bool, busy_system: bool) -> u32 {
    let mut flags = ES_CONTINUOUS;
    if busy_display {
        flags |= ES_DISPLAY_REQUIRED;
    }
    if busy_system {
        flags |= ES_SYSTEM_REQUIRED;
    }
    flags
}

/// OS services the engine may ask the host platform for.
pub trait OsServices {
    /// Shows a modal warning box with already-resolved prompt/message
    /// text (upstream resolves them through `GameText` before calling
    /// `MessageBoxW`) and returns the user's choice.
    fn display_warning_box(
        &mut self,
        prompt: &str,
        message: &str,
        buttons: WarningButtons,
        other: WarningOtherFlags,
    ) -> WarningBoxResult;

    /// Tells the OS to keep the display and/or system awake
    /// (`setBusyState`).
    fn set_busy_state(&mut self, busy_display: bool, busy_system: bool);
}

/// The host platform's OS services: Win32 `MessageBoxW` /
/// `SetThreadExecutionState` on Windows, log-and-default elsewhere
/// (upstream's base `GameEngine` returns `OSDBT_ERROR` and does nothing).
#[derive(Debug, Default)]
pub struct NativeOsServices;

impl OsServices for NativeOsServices {
    fn display_warning_box(
        &mut self,
        prompt: &str,
        message: &str,
        buttons: WarningButtons,
        other: WarningOtherFlags,
    ) -> WarningBoxResult {
        let flags = rts_flags_to_os_flags(buttons, other);
        #[cfg(windows)]
        {
            windows_ffi::message_box(prompt, message, flags)
        }
        #[cfg(not(windows))]
        {
            warn!(prompt, message, flags, "warning box unavailable on this platform");
            WarningBoxResult::Error
        }
    }

    fn set_busy_state(&mut self, busy_display: bool, busy_system: bool) {
        let flags = busy_state_flags(busy_display, busy_system);
        #[cfg(windows)]
        {
            windows_ffi::set_thread_execution_state(flags);
        }
        #[cfg(not(windows))]
        {
            debug!(flags, "busy state is a no-op on this platform");
        }
    }
}

/// Convenience: shows a warning box through `NativeOsServices`.
#[must_use]
pub fn display_warning_box(
    prompt: &str,
    message: &str,
    buttons: WarningButtons,
    other: WarningOtherFlags,
) -> WarningBoxResult {
    NativeOsServices.display_warning_box(prompt, message, buttons, other)
}

/// Convenience: sets the busy state through `NativeOsServices`.
pub fn set_busy_state(busy_display: bool, busy_system: bool) {
    NativeOsServices.set_busy_state(busy_display, busy_system);
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows_ffi {
    use super::WarningBoxResult;

    // Minimal hand-declared Win32 surface: adding a windows-sys dependency
    // for two calls is not justified, and sage-platform is the sanctioned
    // home for FFI (AGENTS.md section 3).
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(hwnd: *mut std::ffi::c_void, text: *const u16, caption: *const u16, flags: u32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetThreadExecutionState(state: u32) -> u32;
    }

    const IDOK: i32 = 1;

    fn wide_nul(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn message_box(prompt: &str, message: &str, flags: u32) -> WarningBoxResult {
        let caption = wide_nul(prompt);
        let text = wide_nul(message);
        // SAFETY: both buffers are NUL-terminated UTF-16 that outlive the
        // call; nullptr owner matches upstream `MessageBoxW(nullptr, ...)`.
        let result = unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                flags,
            )
        };
        if result == IDOK {
            WarningBoxResult::Ok
        } else {
            WarningBoxResult::Cancel
        }
    }

    pub fn set_thread_execution_state(flags: u32) {
        // SAFETY: a plain flags word, no pointers involved.
        unsafe {
            SetThreadExecutionState(flags);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_and_other_flags_translate_to_win32_values() {
        assert_eq!(rts_flags_to_os_flags(WarningButtons::OK, WarningOtherFlags::default()), MB_OK);
        assert_eq!(
            rts_flags_to_os_flags(WarningButtons::CANCEL, WarningOtherFlags::default()),
            MB_OKCANCEL
        );
        // Upstream-faithful quirk: OSDOF_ERRORICON is 0x11 and BitIsSet is
        // a nonzero AND test, so SYSTEM_MODAL (0x01) also trips the error
        // icon check. Callers pass a single other-flag, as upstream does.
        assert_eq!(
            rts_flags_to_os_flags(
                WarningButtons::OK | WarningButtons::CANCEL,
                WarningOtherFlags::SYSTEM_MODAL
            ),
            MB_OKCANCEL | MB_SYSTEMMODAL | MB_ICONERROR
        );
        assert_eq!(
            rts_flags_to_os_flags(WarningButtons::default(), WarningOtherFlags::TASK_MODAL),
            MB_TASKMODAL
        );
        assert_eq!(
            rts_flags_to_os_flags(
                WarningButtons::default(),
                WarningOtherFlags::EXCLAMATION_ICON
            ),
            MB_ICONEXCLAMATION
        );
        // INFORMATION_ICON (0x10) also trips the 0x11 error-icon bit test.
        assert_eq!(
            rts_flags_to_os_flags(
                WarningButtons::default(),
                WarningOtherFlags::INFORMATION_ICON
            ),
            MB_ICONINFORMATION | MB_ICONERROR
        );
    }

    #[test]
    fn busy_state_flags_always_include_continuous() {
        assert_eq!(busy_state_flags(false, false), ES_CONTINUOUS);
        assert_eq!(
            busy_state_flags(true, false),
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED
        );
        assert_eq!(
            busy_state_flags(false, true),
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED
        );
        assert_eq!(
            busy_state_flags(true, true),
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
        );
    }

    #[test]
    fn warning_result_round_trips_raw_values() {
        for result in [WarningBoxResult::Ok, WarningBoxResult::Cancel, WarningBoxResult::Error] {
            assert_eq!(WarningBoxResult::from_raw(result.raw()), result);
        }
        assert_eq!(WarningBoxResult::from_raw(0xDEAD), WarningBoxResult::Cancel);
    }

    #[derive(Default)]
    struct RecordingOsServices {
        shown: Vec<(String, String, WarningButtons, WarningOtherFlags)>,
        busy: Vec<(bool, bool)>,
    }

    impl OsServices for RecordingOsServices {
        fn display_warning_box(
            &mut self,
            prompt: &str,
            message: &str,
            buttons: WarningButtons,
            other: WarningOtherFlags,
        ) -> WarningBoxResult {
            self.shown
                .push((prompt.to_owned(), message.to_owned(), buttons, other));
            WarningBoxResult::Ok
        }

        fn set_busy_state(&mut self, busy_display: bool, busy_system: bool) {
            self.busy.push((busy_display, busy_system));
        }
    }

    #[test]
    fn recording_services_observe_the_requested_calls() {
        let mut services = RecordingOsServices::default();
        let result = services.display_warning_box(
            "Prompt",
            "Message",
            WarningButtons::OK | WarningButtons::CANCEL,
            WarningOtherFlags::SYSTEM_MODAL,
        );
        assert_eq!(result, WarningBoxResult::Ok);
        assert_eq!(services.shown.len(), 1);
        assert_eq!(services.shown[0].0, "Prompt");
        services.set_busy_state(true, false);
        assert_eq!(services.busy, [(true, false)]);
    }
}
