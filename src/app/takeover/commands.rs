//! `hexway.exe --restore-shell`: the one way Hexway runs without a window. It
//! puts the Windows taskbar back from the record, as the documented fix,
//! through the same settling a start uses, under the settle lock, so it
//! never runs beside another settle or a take; a setup, the uninstaller and
//! Hexway's guardian settle the record the same way, in their own process,
//! under the same lock. A Hexway that still runs and holds the taskbar is
//! left to give it back itself.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::failure_lines::{BY_RESTORE_COMMAND, lock_held_detail, settled_detail};
use super::process_hands::ProcessHands;
use super::recovery::{Settled, settle};
use super::way_back::WayBack;
use crate::config::{RestoreFile, default_restore_path, installation_of};
use crate::platform::{SettleLock, machine_guid, process_runs, trace_start};

/// How long a settle by a setup, the uninstaller or a guardian waits for
/// another settle or take to let the settle lock go: a take's bounded waits
/// and a give-back's one retry fit well inside it.
pub(in crate::app) const SETTLE_WAIT: Duration = Duration::from_secs(10);

/// This installation, as the record and `state.ini` name it, when its
/// `MachineGuid` reads.
pub(in crate::app) fn this_installation() -> Option<String> {
    machine_guid().map(|guid| installation_of(&guid))
}

/// The hands of this process over the record, or `None` without a
/// `%LOCALAPPDATA%` to keep it in.
pub(in crate::app) fn process_hands() -> Option<ProcessHands> {
    let path = default_restore_path()?;
    Some(ProcessHands::new(RestoreFile::new(path), this_installation().unwrap_or_default()))
}

/// Put the Windows taskbar back from a record nobody gave back, `by` naming
/// the caller for the trace. `None` without a `%LOCALAPPDATA%`, so no record
/// to read.
pub(in crate::app) fn settle_record(by: &'static str) -> Option<Settled> {
    let mut hands = process_hands()?;
    let read = hands.read_record();
    let settled = settle(&mut hands, &read, WayBack::RestoreCommand.last_end(), process_runs);
    trace_start("record settled", || settled_detail(settled, by));
    Some(settled)
}

/// Settle the record as `settle_record` does, under the settle lock, which a
/// setup and the uninstaller wait for at most `SETTLE_WAIT`: a guardian may
/// be putting back the taskbar of the Hexway they just ended. A lock still
/// held then reads as a holder that runs, since another process has the
/// record in hand.
pub(in crate::app) fn settle_record_locked(by: &'static str) -> Option<Settled> {
    let Some(_lock) = SettleLock::take_within(SETTLE_WAIT) else {
        trace_start("settle refused", || lock_held_detail(by));
        eprintln!("hexway: another process is putting back or hiding Windows' taskbar, so it is left as it is");
        return Some(Settled::HolderRuns);
    };
    settle_record(by)
}

/// `--restore-shell`: put the Windows taskbar back from a record nobody gave
/// back, and say what was done.
pub fn restore_shell() {
    let Some(_lock) = SettleLock::take() else {
        trace_start("settle refused", || lock_held_detail(BY_RESTORE_COMMAND));
        eprintln!("hexway: Hexway is putting back or hiding Windows' taskbar right now: try again in a moment");
        return;
    };
    let Some(settled) = settle_record(BY_RESTORE_COMMAND) else {
        eprintln!("hexway: %LOCALAPPDATA% is unset; there is no note about Windows' taskbar to read");
        return;
    };
    match settled {
        Settled::Nothing => eprintln!("hexway: Hexway had not changed Windows' taskbar"),
        Settled::HolderRuns => eprintln!("hexway: Hexway is running and holds Windows' taskbar: quit it to bring it back"),
        Settled::Restored { checked: true } => eprintln!("hexway: Windows' taskbar is back as it was"),
        Settled::Restored { checked: false } => eprintln!("hexway: Windows' taskbar is back, but its auto-hide was not put back"),
        Settled::ShownOnly => eprintln!("hexway: Windows' taskbar is shown; its auto-hide is left as it is"),
        Settled::Foreign => eprintln!("hexway: the note about Windows' taskbar came from another PC and was set aside"),
    }
}
