//! What the uninstaller's window says of the Windows taskbar: why it stopped
//! a try, and how it is at the end. Pure.

// -- Crate Imports --
use super::steps::{UninstallReport, UninstallStop};
use super::taskbar_stops::{TaskbarNotBack, TaskbarStops};
use crate::app::takeover::Settled;
use crate::ui::{InstallerFacts, RunFailure, TaskbarEnd};

/// What the page says of `stop`, a stop for the taskbar, `stops` counting it.
pub(super) fn taskbar_failure(stop: &UninstallStop, stops: TaskbarStops) -> RunFailure {
    let goes_on_next = stops.next_try() == TaskbarNotBack::GoesOn;
    if *stop == UninstallStop::TaskbarBusy {
        RunFailure::TaskbarBusy { goes_on_next }
    } else {
        RunFailure::TaskbarUnchecked { goes_on_next }
    }
}

/// What the end says of the Windows taskbar: back only when it had been
/// hidden and reads as shown now (`hidden_now`); auto-hide not back when
/// Windows did not confirm it, or another task still had it in hand; a
/// record that settled nothing, a holder still running or a record of another Hexway's never
/// says it is back.
pub(super) fn taskbar_end(report: &UninstallReport, facts: &InstallerFacts, hidden_now: bool) -> TaskbarEnd {
    if hidden_now {
        return TaskbarEnd::Unchanged;
    }
    match report.taskbar {
        Some(Settled::Restored { checked: false } | Settled::ShownOnly | Settled::LockHeld) => TaskbarEnd::AutoHideNotBack,
        Some(Settled::Restored { checked: true }) => TaskbarEnd::Back,
        None if facts.holding => TaskbarEnd::Back,
        Some(Settled::Nothing | Settled::HolderRuns | Settled::Foreign) | None => TaskbarEnd::Unchanged,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{taskbar_end, taskbar_failure};
    use crate::app::takeover::Settled;
    use crate::app::uninstall::taskbar_stops::TaskbarStops;
    use crate::app::uninstall::steps::{UninstallReport, UninstallStop};
    use crate::ui::{InstallerFacts, RunFailure, TaskbarEnd};

    #[test]
    fn the_second_stop_for_the_taskbar_says_the_next_try_goes_on() {
        let mut stops = TaskbarStops::default();
        stops.count();
        assert_eq!(taskbar_failure(&UninstallStop::TaskbarUnchecked, stops), RunFailure::TaskbarUnchecked { goes_on_next: false });
        stops.count();
        assert_eq!(taskbar_failure(&UninstallStop::TaskbarUnchecked, stops), RunFailure::TaskbarUnchecked { goes_on_next: true });
        assert_eq!(taskbar_failure(&UninstallStop::TaskbarBusy, stops), RunFailure::TaskbarBusy { goes_on_next: true });
    }

    #[test]
    fn the_taskbar_is_back_only_when_it_was_hidden_and_reads_as_shown_now() {
        let holding = InstallerFacts { holding: true, ..InstallerFacts::default() };
        let idle = InstallerFacts::default();
        let settled = |taskbar| UninstallReport { taskbar, ..UninstallReport::default() };
        let restored = settled(Some(Settled::Restored { checked: true }));
        assert_eq!(taskbar_end(&restored, &holding, false), TaskbarEnd::Back);
        assert_eq!(taskbar_end(&restored, &holding, true), TaskbarEnd::Unchanged, "still hidden: never said back");
        for partly in [Settled::Restored { checked: false }, Settled::ShownOnly, Settled::LockHeld] {
            assert_eq!(taskbar_end(&settled(Some(partly)), &holding, false), TaskbarEnd::AutoHideNotBack);
        }
        for nothing in [Settled::Nothing, Settled::HolderRuns, Settled::Foreign] {
            assert_eq!(taskbar_end(&settled(Some(nothing)), &holding, false), TaskbarEnd::Unchanged, "{nothing:?}");
        }
        assert_eq!(taskbar_end(&settled(None), &holding, false), TaskbarEnd::Back, "the Hexway that quit gave it back");
        assert_eq!(taskbar_end(&settled(None), &idle, false), TaskbarEnd::Unchanged, "never hidden: not named");
    }
}
