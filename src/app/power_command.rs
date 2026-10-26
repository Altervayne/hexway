//! Restart and Shut down as `shutdown.exe` arguments, and which way each
//! route asks for them. Only Start's power menu and its results carry Shift
//! (`StartRun::ShiftedPower`): Shut down then shuts down fully, and Restart
//! goes to advanced startup. Every other route (a quick command, a routine
//! step, a plain run from Start) asks the plain way, where Shut down takes
//! Fast Startup only while Windows has it on. Pure: nothing here runs.

// -- Crate Imports --
use crate::ui::{QuickAction, StartRun};

/// A power action, and whether Shift named Windows' other way.
pub(super) type PowerRun = (QuickAction, bool);

/// Whether `action` is Restart or Shut down.
fn is_power(action: QuickAction) -> bool {
    matches!(action, QuickAction::Restart | QuickAction::ShutDown)
}

/// The Restart or Shut down a run from Start asks for, with Shift only as
/// `ShiftedPower`; `None` for any other run.
pub(super) fn start_power(run: &StartRun) -> Option<PowerRun> {
    let (action, shifted) = match run {
        StartRun::Quick(action) => (*action, false),
        StartRun::ShiftedPower(action) => (*action, true),
        _ => return None,
    };
    is_power(action).then_some((action, shifted))
}

/// The Restart or Shut down an action reaching the dispatcher asks for: a
/// quick command's, a routine step's, or the bar's, never with Shift.
pub(super) fn dispatched_power(action: QuickAction) -> Option<PowerRun> {
    is_power(action).then_some((action, false))
}

/// `shutdown.exe`'s arguments for `run`, acting at once; `None` for an
/// action that is not Restart or Shut down. Shut down takes Fast Startup's
/// `/hybrid` only while `fast_startup` and without Shift; Restart with Shift
/// goes to advanced startup (`/o`, which Windows takes only beside `/r`).
pub(super) fn power_args((action, shifted): PowerRun, fast_startup: bool) -> Option<Vec<&'static str>> {
    let (mode, option) = match action {
        QuickAction::ShutDown => ("/s", (fast_startup && !shifted).then_some("/hybrid")),
        QuickAction::Restart => ("/r", shifted.then_some("/o")),
        _ => return None,
    };
    Some([mode].into_iter().chain(option).chain(["/t", "0"]).collect())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{dispatched_power, power_args, start_power};
    use crate::config::TileTarget;
    use crate::ui::{QuickAction, StartRun};

    #[test]
    fn shut_down_takes_fast_startup_only_while_windows_has_it_and_shift_always_shuts_down_fully() {
        let shut_down = |shifted, fast_startup| power_args((QuickAction::ShutDown, shifted), fast_startup);
        assert_eq!(shut_down(false, true), Some(vec!["/s", "/hybrid", "/t", "0"]), "Fast Startup on");
        assert_eq!(shut_down(false, false), Some(vec!["/s", "/t", "0"]), "off, or not readable");
        assert_eq!(shut_down(true, true), Some(vec!["/s", "/t", "0"]), "Shift: a full shutdown");
        assert_eq!(shut_down(true, false), Some(vec!["/s", "/t", "0"]));
    }

    #[test]
    fn restart_with_shift_goes_to_advanced_startup_and_never_hybrid() {
        for fast_startup in [false, true] {
            let restart = |shifted| power_args((QuickAction::Restart, shifted), fast_startup);
            assert_eq!(restart(false), Some(vec!["/r", "/t", "0"]));
            assert_eq!(restart(true), Some(vec!["/r", "/o", "/t", "0"]), "/o only beside /r");
        }
        assert_eq!(power_args((QuickAction::Sleep, true), true), None);
    }

    #[test]
    fn only_shifted_power_from_start_carries_shift_and_every_other_route_runs_plain() {
        let shifted = start_power(&StartRun::ShiftedPower(QuickAction::ShutDown)).expect("power");
        assert_eq!(power_args(shifted, true), Some(vec!["/s", "/t", "0"]), "a full shutdown");
        let recovery = start_power(&StartRun::ShiftedPower(QuickAction::Restart)).expect("power");
        assert_eq!(power_args(recovery, true), Some(vec!["/r", "/o", "/t", "0"]));
        let plain = start_power(&StartRun::Quick(QuickAction::ShutDown)).expect("power");
        assert_eq!(power_args(plain, true), Some(vec!["/s", "/hybrid", "/t", "0"]), "a plain run from Start");
        // A quick command, a routine step and the bar reach the dispatcher.
        for action in [QuickAction::ShutDown, QuickAction::Restart] {
            assert_eq!(dispatched_power(action), Some((action, false)));
        }
        let routine_shut_down = dispatched_power(QuickAction::ShutDown).expect("power");
        assert_eq!(power_args(routine_shut_down, true), Some(vec!["/s", "/hybrid", "/t", "0"]));
        assert_eq!(dispatched_power(QuickAction::Sleep), None);
        assert_eq!(start_power(&StartRun::Quick(QuickAction::Hibernate)), None);
        let command = StartRun::Command { target: TileTarget::Routine("r".to_owned()), label: "R".to_owned() };
        assert_eq!(start_power(&command), None, "a command runs its own steps, plain");
    }
}
