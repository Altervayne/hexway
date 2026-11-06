//! The wait for Explorer's taskbar at start. A launch at sign-in can run
//! before Explorer's tray window answers appbar calls, and no bar can reserve
//! its band until it does. Meanwhile the launch services only the messages
//! other processes send it, so a broadcaster never blocks on it and every
//! posted message stays queued for the message loop. It asks the shell for
//! the taskbar's position on each wake and at every probe interval, pinging
//! Explorer's tray window first so a hung one never holds the wait past its
//! bound, and gives up at that bound. A setup's request to quit, posted
//! meanwhile, ends the wait at once. Startup only: nothing waits on the shell
//! once Hexway runs.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WAIT_FAILED, WPARAM};
use windows::Win32::UI::Shell::{ABM_GETTASKBARPOS, APPBARDATA};
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, MWMO_NONE, MsgWaitForMultipleObjectsEx, PM_NOREMOVE, PM_QS_SENDMESSAGE, PeekMessageW, QS_SENDMESSAGE,
    SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW, WM_NULL,
};

// -- Crate Imports --
use super::Error;
use super::appbar_direct::appbar_message;
use super::quit_for_setup::quit_for_setup_message;
use super::system_event::{PendingSystemEvents, note_system_event, take_pending_system_events};
use super::tray::{ExplorerTray, trace_start};

/// The longest rest between two probes when nothing is sent meanwhile.
const PROBE_INTERVAL: Duration = Duration::from_millis(250);
/// The longest a probe waits for Explorer's tray window to answer a ping.
const PING_LIMIT: Duration = Duration::from_millis(250);

// ##################
// # The wait, pure #
// ##################

/// How a wait for the shell ended, with the time it took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShellWait {
    /// The shell answered; `rested` when it did not answer the first probe.
    Ready { waited: Duration, rested: bool },
    NotReady(Duration),
    /// A setup asked Hexway to quit before the shell answered.
    SetupAsked(Duration),
}

/// What the wait reads and does, so the decision runs on a fake clock.
pub(super) trait ShellWaitHands {
    /// The time since the wait began.
    fn elapsed(&self) -> Duration;
    /// Whether Explorer's taskbar answers an appbar call now. A tray window
    /// that does not answer a ping within `limit` counts as not yet.
    fn shell_answers(&mut self, limit: Duration) -> bool;
    /// Whether a setup's request to quit waits in the queue.
    fn setup_asked(&mut self) -> bool;
    /// Rest until a message is sent to this thread or `limit` passes,
    /// servicing what was sent.
    fn rest(&mut self, limit: Duration);
}

/// Probe at once, then after every rest, until the shell answers, a setup
/// asks Hexway to quit, or `bound` has passed. A probe's ping and every rest
/// stop at the bound, so a shell that never answers, hung or absent, ends
/// the wait at the bound exactly.
pub(super) fn wait_with(hands: &mut impl ShellWaitHands, bound: Duration) -> ShellWait {
    let mut rested = false;
    loop {
        let waited = hands.elapsed();
        if waited >= bound {
            return ShellWait::NotReady(waited);
        }
        if hands.shell_answers(PING_LIMIT.min(bound - waited)) {
            return ShellWait::Ready { waited: hands.elapsed(), rested };
        }
        if hands.setup_asked() {
            return ShellWait::SetupAsked(hands.elapsed());
        }
        hands.rest(PROBE_INTERVAL.min(bound.saturating_sub(hands.elapsed())));
        rested = true;
    }
}

/// What stays pending once the shell answered. A wait that rested heard the
/// system's broadcasts with no handler to act on them; everything after the
/// wait reads that state fresh, so only the requests of other programs stay.
pub(super) fn pending_after_wait(pending: PendingSystemEvents, rested: bool) -> PendingSystemEvents {
    if rested { pending.requests_only() } else { pending }
}

/// The error a wait that ran out ends the launch with, and the line that
/// says why.
fn not_ready(waited: Duration) -> (Error, String) {
    let reason = format!(
        "hexway: Explorer's taskbar did not answer appbar calls within {} s, so Hexway ends",
        waited.as_secs()
    );
    (Error::ShellNotReady, reason)
}

// ############
// # The wait #
// ############

/// How a wait that did not fail ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellWaitEnd {
    Ready,
    /// A setup asked Hexway to quit: the launch ends at once.
    SetupAsked,
}

/// Wait until Explorer's taskbar answers appbar calls, at most `bound`. A
/// shell that answers at once returns at once. Returns an error, its reason
/// written, when the bound passes first. UI thread, before any bar exists.
pub fn wait_for_shell(bound: Duration) -> Result<ShellWaitEnd, Error> {
    trace_start("shell wait begins", String::new);
    let mut hands = SystemShellHands { began: Instant::now(), explorer: ExplorerTray::default() };
    match wait_with(&mut hands, bound) {
        ShellWait::Ready { waited, rested } => {
            trace_start("shell ready", || format!("({} ms waited)", waited.as_millis()));
            pending_after_wait(take_pending_system_events(), rested).events().for_each(note_system_event);
            Ok(ShellWaitEnd::Ready)
        }
        ShellWait::SetupAsked(waited) => {
            trace_start("shell wait ended by setup", || format!("({} ms waited)", waited.as_millis()));
            eprintln!("hexway: a setup asked Hexway to quit while it waited for Explorer's taskbar");
            Ok(ShellWaitEnd::SetupAsked)
        }
        ShellWait::NotReady(waited) => {
            trace_start("shell not ready", || format!("({} ms waited)", waited.as_millis()));
            let (error, reason) = not_ready(waited);
            eprintln!("{reason}");
            Err(error)
        }
    }
}

/// The wait's hands on this thread's own queue and the real shell.
struct SystemShellHands {
    began: Instant,
    explorer: ExplorerTray,
}

impl ShellWaitHands for SystemShellHands {
    fn elapsed(&self) -> Duration {
        self.began.elapsed()
    }

    fn shell_answers(&mut self, limit: Duration) -> bool {
        let Some(tray) = self.explorer.find() else {
            return false;
        };
        // `SHAppBarMessage` waits on the tray window with no limit; a ping
        // under one proves the window answers before the probe asks it.
        let milliseconds = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: a message with no data to a window that may be gone; the
        // call waits at most `milliseconds` and never on a hung window.
        let answered = unsafe {
            SendMessageTimeoutW(
                HWND(tray as *mut core::ffi::c_void),
                WM_NULL,
                WPARAM(0),
                LPARAM(0),
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                milliseconds,
                None,
            )
        };
        if answered.0 == 0 {
            return false;
        }
        // The taskbar's position is answered only once Explorer's tray window
        // handles appbar calls, the same calls a bar makes.
        let mut data = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, ..Default::default() };
        appbar_message(ABM_GETTASKBARPOS, &mut data) != 0
    }

    fn setup_asked(&mut self) -> bool {
        let message = quit_for_setup_message();
        if message == 0 {
            return false;
        }
        let mut peeked = MSG::default();
        // SAFETY: looks in this thread's own queue for one registered message
        // and leaves it there.
        unsafe { PeekMessageW(&mut peeked, None, message, message, PM_NOREMOVE) }.as_bool()
    }

    fn rest(&mut self, limit: Duration) {
        let milliseconds = u32::try_from(limit.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: waits on this thread's own queue, with no handles, for a sent
        // message or the timeout.
        let status = unsafe { MsgWaitForMultipleObjectsEx(None, milliseconds, QS_SENDMESSAGE, MWMO_NONE) };
        if status == WAIT_FAILED {
            // Never probe in a tight loop when the queue cannot be waited on.
            std::thread::sleep(limit);
            return;
        }
        let mut message = MSG::default();
        // SAFETY: services the messages sent to this thread; with only sent
        // messages in its filter it retrieves and removes nothing posted.
        unsafe {
            let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        PING_LIMIT, PROBE_INTERVAL, ShellWait, ShellWaitHands, not_ready, pending_after_wait, wait_for_shell, wait_with,
    };
    use crate::platform::Error;
    use crate::platform::system_event::{PendingSystemEvents, SystemEvent};
    use std::time::Duration;

    /// A fake clock and shell: the shell answers from probe `ready_at` on
    /// (never when `None`), a hung shell holds each probe for its whole
    /// limit, a rest wakes early after `wake_after` when set, and a setup
    /// asks once `setup_after` rests have passed.
    struct FakeHands {
        clock: Duration,
        probes: u32,
        rests: u32,
        ready_at: Option<u32>,
        hung: bool,
        wake_after: Option<Duration>,
        setup_after: Option<u32>,
        longest_rest: Duration,
    }

    impl FakeHands {
        fn new(ready_at: Option<u32>) -> Self {
            FakeHands {
                clock: Duration::ZERO,
                probes: 0,
                rests: 0,
                ready_at,
                hung: false,
                wake_after: None,
                setup_after: None,
                longest_rest: Duration::ZERO,
            }
        }
    }

    impl ShellWaitHands for FakeHands {
        fn elapsed(&self) -> Duration {
            self.clock
        }

        fn shell_answers(&mut self, limit: Duration) -> bool {
            self.probes += 1;
            if self.hung {
                self.clock += limit;
                return false;
            }
            self.ready_at.is_some_and(|ready_at| self.probes >= ready_at)
        }

        fn setup_asked(&mut self) -> bool {
            self.setup_after.is_some_and(|after| self.rests >= after)
        }

        fn rest(&mut self, limit: Duration) {
            self.rests += 1;
            self.longest_rest = self.longest_rest.max(limit);
            self.clock += self.wake_after.map_or(limit, |wake| wake.min(limit));
        }
    }

    const TWO_MINUTES: Duration = Duration::from_secs(120);

    #[test]
    fn a_shell_that_answers_at_once_ends_the_wait_without_a_rest() {
        let mut hands = FakeHands::new(Some(1));
        assert_eq!(wait_with(&mut hands, TWO_MINUTES), ShellWait::Ready { waited: Duration::ZERO, rested: false });
        assert_eq!((hands.probes, hands.rests), (1, 0));
    }

    #[test]
    fn a_shell_that_answers_later_is_probed_at_every_interval_until_it_does() {
        let mut hands = FakeHands::new(Some(5));
        assert_eq!(wait_with(&mut hands, TWO_MINUTES), ShellWait::Ready { waited: PROBE_INTERVAL * 4, rested: true });
        assert_eq!(hands.probes, 5);
        assert_eq!(hands.longest_rest, PROBE_INTERVAL);
    }

    #[test]
    fn a_sent_message_wakes_the_wait_for_an_early_probe() {
        let mut hands = FakeHands::new(Some(3));
        hands.wake_after = Some(Duration::from_millis(40));
        let waited = Duration::from_millis(80);
        assert_eq!(wait_with(&mut hands, TWO_MINUTES), ShellWait::Ready { waited, rested: true });
    }

    #[test]
    fn a_shell_that_never_answers_ends_the_wait_at_two_minutes_exactly() {
        let mut hands = FakeHands::new(None);
        assert_eq!(wait_with(&mut hands, TWO_MINUTES), ShellWait::NotReady(TWO_MINUTES));
        // A probe at the start and one after each interval but the last.
        assert_eq!(hands.probes, 480);
    }

    #[test]
    fn a_hung_tray_window_counts_as_not_ready_and_the_bound_stays_exact() {
        let mut hands = FakeHands::new(Some(1));
        hands.hung = true;
        assert_eq!(wait_with(&mut hands, TWO_MINUTES), ShellWait::NotReady(TWO_MINUTES));
        // Each round is one held ping and one rest.
        assert_eq!(hands.probes, 240);
        let bound = Duration::from_millis(1_100);
        let mut hands = FakeHands::new(None);
        hands.hung = true;
        assert_eq!(wait_with(&mut hands, bound), ShellWait::NotReady(bound));
        assert!(PING_LIMIT <= PROBE_INTERVAL);
    }

    #[test]
    fn the_last_rest_stops_at_a_bound_between_two_intervals() {
        let bound = Duration::from_millis(1_100);
        let mut hands = FakeHands::new(None);
        assert_eq!(wait_with(&mut hands, bound), ShellWait::NotReady(bound));
        assert_eq!(hands.probes, 5);
    }

    #[test]
    fn a_shell_that_answers_on_the_last_probe_is_ready() {
        let mut hands = FakeHands::new(Some(480));
        let waited = TWO_MINUTES - PROBE_INTERVAL;
        assert_eq!(wait_with(&mut hands, TWO_MINUTES), ShellWait::Ready { waited, rested: true });
    }

    #[test]
    fn a_setup_s_request_ends_the_wait_at_the_next_look_and_a_ready_shell_comes_first() {
        let mut hands = FakeHands::new(None);
        hands.setup_after = Some(3);
        assert_eq!(wait_with(&mut hands, TWO_MINUTES), ShellWait::SetupAsked(PROBE_INTERVAL * 3));
        let mut hands = FakeHands::new(Some(1));
        hands.setup_after = Some(0);
        assert_eq!(wait_with(&mut hands, TWO_MINUTES), ShellWait::Ready { waited: Duration::ZERO, rested: false });
    }

    #[test]
    fn a_wait_that_rested_keeps_only_the_requests_and_one_that_did_not_keeps_everything() {
        let pending = PendingSystemEvents::default()
            .with(SystemEvent::ShellRestarted)
            .with(SystemEvent::DisplayChanged)
            .with(SystemEvent::AppbarLayout)
            .with(SystemEvent::SettingsRequested)
            .with(SystemEvent::QuitForSetup);
        let kept: Vec<_> = pending_after_wait(pending, true).events().collect();
        assert_eq!(kept, [SystemEvent::SettingsRequested, SystemEvent::QuitForSetup]);
        assert_eq!(pending_after_wait(pending, false), pending);
    }

    #[test]
    fn a_wait_that_ran_out_ends_with_its_error_and_says_why() {
        let (error, reason) = not_ready(Duration::from_millis(120_000));
        assert!(matches!(error, Error::ShellNotReady));
        assert_eq!(reason, "hexway: Explorer's taskbar did not answer appbar calls within 120 s, so Hexway ends");
    }

    #[test]
    fn hexway_waits_for_the_shell_after_the_single_instance_step_and_before_reading_monitors() {
        let source = include_str!("../lib.rs");
        let at = |text: &str| source.find(text).unwrap_or_else(|| panic!("{text} is gone from lib.rs"));
        let settled = at("\"single instance settled\"");
        let wait = at("wait_for_shell(SHELL_WAIT_LIMIT)?");
        let monitors = at("enumerate_monitors()?");
        assert!(settled < wait && wait < monitors);
    }

    #[test]
    #[ignore = "asks the real shell; run by hand with Explorer's taskbar up"]
    fn the_running_shell_answers_at_once() {
        assert!(wait_for_shell(Duration::from_secs(1)).is_ok());
    }
}
