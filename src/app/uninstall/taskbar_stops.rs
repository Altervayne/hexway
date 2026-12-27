//! How often the Windows taskbar may stop an uninstall: a try stops while
//! the taskbar is not free yet or Windows does not confirm its auto-hide put
//! back, and after two such stops the next one goes on, so nobody is kept
//! from uninstalling. Pure.

/// Whether a taskbar not free yet, or not confirmed back, stops the
/// uninstall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TaskbarNotBack {
    Stops,
    GoesOn,
}

/// The stops for the taskbar so far, over the tries of one uninstall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct TaskbarStops(u32);

impl TaskbarStops {
    /// The stops after which a try goes on whatever the taskbar says.
    const MOST: u32 = 2;

    /// What the taskbar does to the next try.
    pub(super) fn next_try(self) -> TaskbarNotBack {
        if self.0 < Self::MOST { TaskbarNotBack::Stops } else { TaskbarNotBack::GoesOn }
    }

    pub(super) fn count(&mut self) {
        self.0 += 1;
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TaskbarNotBack, TaskbarStops};
    use crate::app::takeover::Settled;
    use crate::app::quit_programs::ProgramsQuit;
    use crate::app::uninstall::steps::{UninstallChoice, UninstallStop, run_steps, run_steps_unasked};
    use crate::app::uninstall::steps_tests::{KEPT_ORDER, Recorder};

    #[test]
    fn the_taskbar_stops_two_tries_and_the_third_removes_hexway_and_says_what_it_left() {
        for settled in [Settled::Restored { checked: false }, Settled::LockHeld] {
            let mut stops = TaskbarStops::default();
            for attempt in 1..=2 {
                let mut hands = Recorder { settled: Some(settled), ..Recorder::default() };
                let report = run_steps(&mut hands, UninstallChoice::KeepSettings, stops.next_try());
                assert!(report.stopped.is_some(), "try {attempt}");
                assert_eq!(hands.steps, KEPT_ORDER[..3], "try {attempt} removes nothing");
                stops.count();
            }
            let mut hands = Recorder { settled: Some(settled), ..Recorder::default() };
            let report = run_steps(&mut hands, UninstallChoice::KeepSettings, stops.next_try());
            assert_eq!((report.stopped, report.taskbar), (None, Some(settled)));
            assert_eq!(hands.steps, KEPT_ORDER, "settled once more, then every step");
        }
        let mut holder = Recorder { settled: Some(Settled::HolderRuns), ..Recorder::default() };
        let report = run_steps(&mut holder, UninstallChoice::KeepSettings, TaskbarNotBack::GoesOn);
        assert_eq!(report.stopped, Some(UninstallStop::HolderRuns), "a Hexway that holds it always stops it");
    }

    #[test]
    fn an_uninstall_with_nobody_to_ask_settles_twice_and_then_goes_on() {
        for settled in [Settled::Restored { checked: false }, Settled::LockHeld] {
            let mut hands = Recorder { settled: Some(settled), ..Recorder::default() };
            let report = run_steps_unasked(&mut hands, UninstallChoice::KeepSettings);
            assert_eq!((report.stopped, report.taskbar), (None, Some(settled)));
            assert_eq!(hands.steps[..3], KEPT_ORDER[..3]);
            assert_eq!(hands.steps[3..], KEPT_ORDER);
        }
        let mut answering = Recorder::default();
        run_steps_unasked(&mut answering, UninstallChoice::KeepSettings);
        assert_eq!(answering.steps, KEPT_ORDER, "one round when Windows answers");
        let mut running = Recorder { quits: ProgramsQuit::StillRunning, ..Recorder::default() };
        let report = run_steps_unasked(&mut running, UninstallChoice::KeepSettings);
        assert_eq!((report.stopped, running.steps.len()), (Some(UninstallStop::HexwayRunning), 3), "not tried again");
    }
}
