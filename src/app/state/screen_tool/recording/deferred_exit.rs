//! Quitting while a recording runs: the recording is asked to stop first,
//! the message loop keeps running so its file finishes and its last outcome
//! is taken, and the loop ends once no recorder still owes its file, or when
//! the cap passes, whichever comes first. Meanwhile Hexway hears only the
//! recorders and the cap: every other system event and timer is let go, so
//! nothing it gave back on the way out (the Windows taskbar) is taken again,
//! and a screen tool asked for says Hexway is closing. A file still
//! finishing at the cap is left to the recorder's own stop on drop; a crash
//! past that leaves a partial that plays to its last fragment, saved at the
//! next start.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::ScreenTool;
use super::super::super::AppState;
use super::super::super::timers::TimerTick;
use super::super::super::timers::tool_timers::ToolTick;
use crate::platform::{SystemEvent, request_exit};
use crate::ui::SavedAfter;

/// The longest a quit waits for a recording's file.
pub(super) const EXIT_CAP: Duration = Duration::from_secs(10);

/// Whether a quit asked at `asked` ends the loop at `now`: once no recorder
/// `owes` its file, or the cap passed.
pub(super) fn exit_due(asked: Instant, now: Instant, owes: bool) -> bool {
    !owes || now >= asked + EXIT_CAP
}

/// How long from `now` until the cap of a quit asked at `asked` passes.
pub(super) fn exit_wake(asked: Instant, now: Instant) -> Duration {
    (asked + EXIT_CAP).saturating_duration_since(now)
}

/// When the recording's timer next wakes: for the run's own next step, or
/// for a quit's cap, whichever comes first.
pub(super) fn timer_wake(run: Option<Duration>, cap: Option<Duration>) -> Option<Duration> {
    match (run, cap) {
        (Some(run), Some(cap)) => Some(run.min(cap)),
        (run, cap) => run.or(cap),
    }
}

/// When a quit was first asked, given the ask kept and `now`, and whether
/// this ask is the first, which stops the recording.
pub(super) fn exit_ask(kept: Option<Instant>, now: Instant) -> (Instant, bool) {
    match kept {
        Some(asked) => (asked, false),
        None => (now, true),
    }
}

/// Whether `event` is heard while Hexway quits: the workers' signal, which
/// carries the recorders' outcomes, and Setup's ask, which quits as before.
pub(super) fn heard_while_quitting(event: SystemEvent) -> bool {
    matches!(event, SystemEvent::WorkResultsReady | SystemEvent::QuitForSetup)
}

/// Whether `tick` runs while Hexway quits: the recording's own timer, which
/// carries the cap.
pub(super) fn ticks_while_quitting(tick: TimerTick) -> bool {
    matches!(tick, TimerTick::Tool(ToolTick::Recording))
}

impl ScreenTool {
    /// Whether `event` is heard now: every one, unless Hexway quits.
    pub(in crate::app::state) fn hears_event(&self, event: SystemEvent) -> bool {
        !self.quitting() || heard_while_quitting(event)
    }

    /// Whether `tick` runs now: every one, unless Hexway quits.
    pub(in crate::app::state) fn runs_tick(&self, tick: TimerTick) -> bool {
        !self.quitting() || ticks_while_quitting(tick)
    }
}

impl AppState {
    /// Ask the recordings to stop, at once and only once: the quit's first
    /// step, before anything else it does.
    pub(in crate::app::state) fn stop_recordings_for_exit(&mut self) {
        let (asked, first) = exit_ask(self.screen_tool.lifecycle.exit_asked, Instant::now());
        self.screen_tool.lifecycle.exit_asked = Some(asked);
        if first {
            self.stop_recording_for(SavedAfter::Asked);
        }
    }

    /// End the message loop once the recordings have finished their files,
    /// at most the cap after the first ask; at once when none runs. Asked
    /// again on each of their outcomes and at the cap. A removal the history
    /// still holds for Undo is written first, while its writers run.
    pub(in crate::app::state) fn exit_after_recordings(&mut self) {
        self.commit_history_hold();
        self.stop_recordings_for_exit();
        let now = Instant::now();
        let asked = self.screen_tool.lifecycle.exit_asked.unwrap_or(now);
        self.drain_recording();
        if exit_due(asked, now, self.screen_tool.records()) {
            if self.screen_tool.records() {
                eprintln!("hexway: the recording's file did not finish before the quit; it plays to its last part");
            }
            return request_exit();
        }
        self.arm_recording_timer();
    }

    /// The recording's timer woke: a quit waiting for a file ends at its
    /// cap.
    pub(super) fn exit_cap_passed(&mut self) {
        if self.screen_tool.quitting() {
            self.exit_after_recordings();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EXIT_CAP, exit_ask, exit_due, exit_wake, heard_while_quitting, ticks_while_quitting, timer_wake};
    use crate::app::state::timers::TimerTick;
    use crate::app::state::timers::tool_timers::ToolTick;
    use crate::platform::SystemEvent;
    use std::time::{Duration, Instant};

    #[test]
    fn a_quit_ends_at_once_with_nothing_owed_waits_for_a_file_and_never_past_the_cap() {
        let asked = Instant::now();
        assert!(exit_due(asked, asked, false), "nothing records: the loop ends now");
        assert!(!exit_due(asked, asked, true), "the file finishes first");
        assert!(!exit_due(asked, asked + EXIT_CAP - Duration::from_millis(1), true));
        assert!(exit_due(asked, asked + Duration::from_secs(3), false), "the file finished in 3 s");
        assert!(exit_due(asked, asked + EXIT_CAP, true), "the cap ends the wait");
        assert_eq!(EXIT_CAP, Duration::from_secs(10));
        assert_eq!(exit_wake(asked, asked + Duration::from_secs(4)), Duration::from_secs(6));
        assert_eq!(exit_wake(asked, asked + Duration::from_secs(12)), Duration::ZERO);
    }

    #[test]
    fn a_wedged_recorder_still_exits_at_the_cap() {
        let asked = Instant::now();
        // A recorder that never answers wakes the run only at its 15 s end
        // deadline; the timer wakes at the cap first, and the cap ends it.
        let wake = timer_wake(Some(Duration::from_secs(15)), Some(exit_wake(asked, asked))).expect("a wake");
        assert_eq!(wake, EXIT_CAP);
        assert!(exit_due(asked, asked + wake, true), "still owed, the loop ends");
        assert_eq!(timer_wake(None, Some(Duration::from_secs(2))), Some(Duration::from_secs(2)), "no run left");
        assert_eq!(timer_wake(Some(Duration::from_millis(400)), Some(EXIT_CAP)), Some(Duration::from_millis(400)));
        assert_eq!(timer_wake(None, None), None, "nothing to wake for");
    }

    #[test]
    fn only_the_first_ask_stops_the_recording_and_the_cap_runs_from_it() {
        let first = Instant::now();
        assert_eq!(exit_ask(None, first), (first, true), "the first ask raises the stop");
        let later = first + Duration::from_secs(4);
        assert_eq!(exit_ask(Some(first), later), (first, false), "a later ask keeps the first's cap");
    }

    #[test]
    fn while_quitting_only_the_recorders_signal_setup_s_ask_and_the_cap_are_heard() {
        assert!(heard_while_quitting(SystemEvent::WorkResultsReady));
        assert!(heard_while_quitting(SystemEvent::QuitForSetup));
        for event in [
            SystemEvent::SettingsRequested,
            SystemEvent::StartHotkeyPressed,
            SystemEvent::HotkeyPressed,
            SystemEvent::ModuleOpenRequested,
            SystemEvent::TaskbarShown,
            SystemEvent::AppbarLayout,
            SystemEvent::ShellRestarted,
            SystemEvent::DisplayChanged,
        ] {
            assert!(!heard_while_quitting(event), "{event:?}");
        }
        assert!(ticks_while_quitting(TimerTick::Tool(ToolTick::Recording)));
        assert!(!ticks_while_quitting(TimerTick::Clock), "the clock would take the taskbar again");
        assert!(!ticks_while_quitting(TimerTick::Tool(ToolTick::SnapChip)));
    }
}
