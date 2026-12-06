//! Ported from: Core/GameEngineDevice/Source/Win32Device/Common/Win32GameEngine.cpp.
//! Pure event-loop pacing decisions extracted from `WindowApplication` so
//! the catch-up loop, exit polling, minimized suppression, and suspend
//! handling can be tested without a display. Upstream spins in
//! `serviceWindowsOS` while the window is iconic; the winit replacement
//! suppresses redraws while minimized and keeps the same deadline grid.

use std::time::{Duration, Instant};

/// What `about_to_wait` should make the event loop do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitDecision {
    /// Exit the event loop (`exit_requested` won the poll).
    Exit,
    /// Sleep until the given redraw deadline.
    WaitUntil(Instant),
    /// Leave the current control flow unchanged (wait for OS events).
    Wait,
}

/// Advances a redraw deadline past `now` in whole `interval` steps,
/// preserving the original deadline grid (the catch-up loop in
/// `WindowApplication::new_events` for `ResumeTimeReached`).
///
/// A zero `interval` returns `next` unchanged; validated window configs
/// reject zero intervals, but the pure function stays total.
#[must_use]
pub fn advance_deadline(next: Instant, interval: Duration, now: Instant) -> Instant {
    if interval.is_zero() {
        return next;
    }
    let mut deadline = next;
    while deadline <= now {
        deadline += interval;
    }
    deadline
}

/// Decides the `ResumeTimeReached` handling: whether to request a redraw
/// (suppressed while minimized) and the next redraw deadline.
#[must_use]
pub fn on_resume_time_reached(
    minimized: bool,
    next_redraw: Option<Instant>,
    interval: Option<Duration>,
    now: Instant,
) -> (bool, Option<Instant>) {
    let advanced = match (next_redraw, interval) {
        (Some(next), Some(interval)) => Some(advance_deadline(next, interval, now)),
        _ => next_redraw,
    };
    (!minimized, advanced)
}

/// Decides `about_to_wait`: an exit request always wins; otherwise the
/// loop waits until the next redraw deadline when one is scheduled.
#[must_use]
pub const fn decide_about_to_wait(
    exit_requested: bool,
    next_redraw: Option<Instant>,
) -> WaitDecision {
    if exit_requested {
        WaitDecision::Exit
    } else if let Some(deadline) = next_redraw {
        WaitDecision::WaitUntil(deadline)
    } else {
        WaitDecision::Wait
    }
}

/// Whether `resumed` should create a fresh window: only when none is
/// currently held (after suspension the window is dropped, so the next
/// resume recreates the surface).
#[must_use]
pub const fn should_create_window(has_window: bool) -> bool {
    !has_window
}

/// Whether a close request should exit the loop, honoring the handler's
/// veto (`close_requested` returning `false` keeps the app running).
#[must_use]
pub const fn should_exit_on_close(close_allowed: bool) -> bool {
    close_allowed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fake handler recording the decisions a scripted event sequence
    /// would produce, without any window existing.
    #[derive(Default)]
    struct FakeHandler {
        calls: Vec<&'static str>,
        close_allowed: bool,
        exit_requested: bool,
    }

    impl FakeHandler {
        fn close_requested(&mut self) -> bool {
            self.calls.push("close_requested");
            self.close_allowed
        }

        fn poll_exit(&self) -> bool {
            self.exit_requested
        }
    }

    #[test]
    fn catch_up_loop_lands_back_on_the_deadline_grid() {
        let start = Instant::now();
        let interval = Duration::from_millis(16);
        let now = start + Duration::from_millis(100);
        let deadline = advance_deadline(start, interval, now);
        assert!(deadline > now, "deadline is in the future after catch-up");
        assert!(
            deadline <= now + interval,
            "deadline is at most one interval ahead, got {deadline:?} for now {now:?}"
        );
        // The grid alignment is preserved: deadline - start is a whole
        // number of intervals (7 * 16ms = 112ms > 100ms).
        assert_eq!(deadline, start + Duration::from_millis(112));
        // A deadline in the future is returned unchanged.
        assert_eq!(
            advance_deadline(now + interval, interval, now),
            now + interval
        );
        // Zero interval stays total instead of spinning forever.
        assert_eq!(advance_deadline(start, Duration::ZERO, now), start);
    }

    #[test]
    fn resume_time_requests_redraw_unless_minimized() {
        let start = Instant::now();
        let interval = Duration::from_millis(16);
        let (redraw, next) =
            on_resume_time_reached(false, Some(start), Some(interval), start);
        assert!(redraw);
        assert_eq!(next, Some(start + interval));

        let (redraw, next) =
            on_resume_time_reached(true, Some(start), Some(interval), start);
        assert!(!redraw, "minimized windows do not request redraws");
        assert_eq!(next, Some(start + interval), "deadline still advances");

        let (redraw, next) = on_resume_time_reached(false, None, None, start);
        assert!(redraw);
        assert_eq!(next, None);
    }

    #[test]
    fn exit_poll_wins_over_the_redraw_deadline() {
        let deadline = Instant::now() + Duration::from_millis(16);
        assert_eq!(
            decide_about_to_wait(true, Some(deadline)),
            WaitDecision::Exit
        );
        assert_eq!(
            decide_about_to_wait(false, Some(deadline)),
            WaitDecision::WaitUntil(deadline)
        );
        assert_eq!(decide_about_to_wait(false, None), WaitDecision::Wait);
        assert_eq!(decide_about_to_wait(true, None), WaitDecision::Exit);
    }

    #[test]
    fn window_creation_is_skipped_while_a_window_lives() {
        assert!(should_create_window(false));
        assert!(!should_create_window(true));
    }

    #[test]
    fn scripted_sequence_covers_veto_suspend_and_exit_without_a_display() {
        let mut handler = FakeHandler {
            calls: Vec::new(),
            close_allowed: false,
            exit_requested: false,
        };
        let interval = Duration::from_millis(16);
        let mut next_redraw = Some(Instant::now());
        let now = Instant::now();

        // A vetoed close keeps the loop alive.
        assert!(!should_exit_on_close(handler.close_requested()));
        // No exit requested: wait for the redraw deadline.
        assert!(matches!(
            decide_about_to_wait(handler.poll_exit(), next_redraw),
            WaitDecision::WaitUntil(_)
        ));

        // Suspend drops the window; the next resume must recreate it.
        let mut has_window = false; // suspended() dropped the window
        assert!(should_create_window(has_window));
        has_window = true; // resumed() created it
        assert!(!should_create_window(has_window));

        // Redraw pacing continues from the pre-suspend deadline.
        let (redraw, advanced) =
            on_resume_time_reached(false, next_redraw, Some(interval), now);
        assert!(redraw);
        next_redraw = advanced;

        // The handler allows close now, and the exit poll fires.
        handler.close_allowed = true;
        assert!(should_exit_on_close(handler.close_requested()));
        handler.exit_requested = true;
        assert_eq!(
            decide_about_to_wait(handler.poll_exit(), next_redraw),
            WaitDecision::Exit
        );
        assert_eq!(handler.calls, ["close_requested", "close_requested"]);
    }
}
