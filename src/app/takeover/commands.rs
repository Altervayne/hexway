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
use super::settle_again::settle_again;
use super::way_back::WayBack;
use crate::config::{RecordRead, RestoreFile, RestoreRecord, default_restore_path, installation_of};
use crate::platform::{SettleLock, machine_guid, process_runs, trace_start};

/// How long a settle by a setup, the uninstaller or a guardian waits for
/// another settle or take to let the settle lock go: either fits inside it on
/// an Explorer that answers, and one held up longer has the waiter stop.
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

/// Settle the record as it reads now, the end unknown unless it says how.
fn settle_now(hands: &mut ProcessHands) -> Settled {
    let read = hands.read_record();
    settle(hands, &read, WayBack::RestoreCommand.last_end(), process_runs)
}

/// Put the Windows taskbar back from a record nobody gave back, `by` naming
/// the caller for the trace; a busy Explorer is waited for, bounded. `lock`
/// covers the first settle, and each later one takes it afresh, so nobody
/// else is kept out while Explorer is waited for. `None` without a
/// `%LOCALAPPDATA%`, so no record to read.
fn settle_record(by: &'static str, lock: SettleLock) -> Option<Settled> {
    let mut hands = process_hands()?;
    let settled = settle_now(&mut hands);
    drop(lock);
    let settled = settle_again(&mut hands, settled, || false, |hands| match SettleLock::take() {
        Some(_lock) => settle_now(hands),
        None => Settled::LockHeld,
    });
    trace_start("record settled", || settled_detail(settled, by));
    Some(settled)
}

/// Settle once, with no wait for the lock and no later look, a hold whose
/// holder is gone: for a setup or an uninstall that stops with a Hexway not
/// seen to quit. A record with no hold that reads changes nothing, since a
/// Hexway may still run.
pub(in crate::app) fn settle_record_once(by: &'static str) -> Option<Settled> {
    let Some(_lock) = SettleLock::take() else {
        trace_start("settle refused", || lock_held_detail(by));
        return Some(Settled::LockHeld);
    };
    let mut hands = process_hands()?;
    let settled = if holds_one(&hands.read_record()) { settle_now(&mut hands) } else { Settled::Nothing };
    trace_start("record settled", || settled_detail(settled, by));
    Some(settled)
}

/// Whether `read` is a hold that reads.
fn holds_one(read: &RecordRead) -> bool {
    matches!(read, RecordRead::Here(RestoreRecord { hold: Some(_), .. }) | RecordRead::Newer(_))
}

/// Settle the record as `settle_record` does, under the settle lock, which a
/// setup and the uninstaller wait for at most `SETTLE_WAIT`: a guardian may
/// be putting back the taskbar of the Hexway they just ended. A lock still
/// held then leaves the record to the process that has it in hand.
pub(in crate::app) fn settle_record_locked(by: &'static str) -> Option<Settled> {
    let Some(lock) = SettleLock::take_within(SETTLE_WAIT) else {
        trace_start("settle refused", || lock_held_detail(by));
        eprintln!("hexway: another process is putting back or hiding Windows' taskbar, so it is left as it is");
        return Some(Settled::LockHeld);
    };
    settle_record(by, lock)
}

/// `--restore-shell`: put the Windows taskbar back from a record nobody gave
/// back, and say what was done.
pub fn restore_shell() {
    let Some(lock) = SettleLock::take() else {
        trace_start("settle refused", || lock_held_detail(BY_RESTORE_COMMAND));
        eprintln!("hexway: Hexway is putting back or hiding Windows' taskbar right now: try again in a moment");
        return;
    };
    let Some(settled) = settle_record(BY_RESTORE_COMMAND, lock) else {
        eprintln!("hexway: %LOCALAPPDATA% is unset; there is no note about Windows' taskbar to read");
        return;
    };
    match settled {
        // Only a wait for the lock ends so; this command had it.
        Settled::LockHeld => {}
        Settled::Nothing => eprintln!("hexway: Hexway had not changed Windows' taskbar"),
        Settled::HolderRuns => eprintln!("hexway: Hexway is running and holds Windows' taskbar: quit it to bring it back"),
        Settled::Restored { checked: true } => eprintln!("hexway: Windows' taskbar is back as it was"),
        Settled::Restored { checked: false } => eprintln!("hexway: Windows' taskbar is back, but its auto-hide was not put back"),
        Settled::ShownOnly => eprintln!("hexway: Windows' taskbar is shown; its auto-hide is left as it is"),
        Settled::Foreign => eprintln!("hexway: the note about Windows' taskbar came from another PC and was set aside"),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::holds_one;
    use crate::config::{Hold, RecordRead, RestoreRecord};

    #[test]
    fn only_a_hold_that_reads_is_settled_while_a_hexway_may_run() {
        let hold = Hold { owner_id: 1, owner_started: 1, before: 2, applied: 3, taken_at: 0 };
        assert!(holds_one(&RecordRead::Here(RestoreRecord { hold: Some(hold), ..RestoreRecord::default() })));
        assert!(holds_one(&RecordRead::Newer(hold)));
        for read in [RecordRead::Absent, RecordRead::Damaged, RecordRead::Foreign, RecordRead::Here(RestoreRecord::default())] {
            assert!(!holds_one(&read), "{read:?}");
        }
    }
}
