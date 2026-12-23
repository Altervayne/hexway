//! Hexway's guardian from the UI side. A take has one watch before it
//! records the hold, or does not happen: the guardian of the last hold, if
//! it has not ended since it was told of the give-back, still watches this
//! Hexway and is kept; else a new one starts. Every give-back tells the
//! guardian, which ends once the record no longer names this Hexway. A
//! worker waits on the guardian's end and wakes the UI thread: one lost
//! while the hold stands is started once more per hold, and a second loss
//! is said on stderr, the hold going on with the next start as its net.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use crate::app::launch_mode::guardian_arguments;
use crate::app::takeover::{HELD, guardian_lost_detail};
use crate::platform::{GuardianProcess, own_process, trace_start};

/// How long a take waits for the guardian of the last hold to end.
const LEAVE_LIMIT: Duration = Duration::from_secs(2);

/// The guardians the UI thread knows of.
#[derive(Default)]
pub(in crate::app::state) struct GuardianSide {
    /// The guardian of the hold in place, or of the take under way.
    watching: Option<GuardianProcess>,
    /// The guardian of the last hold, told of its give-back.
    leaving: Option<GuardianProcess>,
    /// The guardian of this hold was started once more.
    restarted: bool,
}

impl AppState {
    /// Have a guardian watch this Hexway for a take. Returns whether one
    /// does.
    pub(super) fn guard_take(&mut self) -> bool {
        let side = &mut self.takeover.guardian;
        side.restarted = false;
        if let Some(leaving) = side.leaving.take() {
            // One that does not end was told while its hold still read as
            // this Hexway's: it watches still.
            if !leaving.ended_within(LEAVE_LIMIT) && side.watching.is_none() {
                side.watching = Some(leaving);
            }
        }
        if side.watching.as_ref().is_some_and(|guardian| !guardian.has_ended()) {
            return true;
        }
        let started = self.start_guardian_process();
        self.takeover.guardian.watching = started;
        self.takeover.guardian.watching.is_some()
    }

    /// Tell the guardian the taskbar was given back, or that a take was
    /// refused; it ends once the record no longer names this Hexway. One
    /// told before, that still watches, is told again.
    pub(in crate::app::state) fn release_guardian(&mut self) {
        let side = &mut self.takeover.guardian;
        let leaving = side.leaving.take().filter(|guardian| !guardian.has_ended());
        if let Some(guardian) = side.watching.take().or(leaving) {
            if !guardian.post_released() {
                eprintln!("hexway: the guardian of Windows' taskbar could not be told it was given back");
            }
            side.leaving = Some(guardian);
        }
    }

    /// A guardian ended: the last hold's is let go; this hold's is started
    /// once more while the hold stands.
    pub(in crate::app::state) fn on_guardian_ended(&mut self) {
        let side = &mut self.takeover.guardian;
        if side.leaving.as_ref().is_some_and(GuardianProcess::has_ended) {
            side.leaving = None;
        }
        if !side.watching.as_ref().is_some_and(GuardianProcess::has_ended) {
            return;
        }
        side.watching = None;
        if !self.takeover.phase.holds() || !HELD.holds() {
            return;
        }
        if std::mem::replace(&mut self.takeover.guardian.restarted, true) {
            eprintln!("hexway: the guardian of Windows' taskbar stopped again; the next start of Hexway puts the taskbar back");
            trace_start("guardian lost", || guardian_lost_detail(false, true));
            return;
        }
        let restarted = self.start_guardian_process();
        let started = restarted.is_some();
        self.takeover.guardian.watching = restarted;
        trace_start("guardian lost", || guardian_lost_detail(started, false));
        if !started {
            eprintln!("hexway: the guardian of Windows' taskbar stopped and could not be started again");
        }
    }

    /// Start a guardian of this process, said on stderr when it fails.
    fn start_guardian_process(&self) -> Option<GuardianProcess> {
        let (process_id, started) = own_process();
        match GuardianProcess::start(&guardian_arguments(process_id, started), self.host.handle().worker_poster()) {
            Ok(guardian) => {
                trace_start("guardian started", || format!("(guardian={})", guardian.process_id()));
                Some(guardian)
            }
            Err(failure) => {
                eprintln!("hexway: no guardian of Windows' taskbar could be started: {failure:?}");
                trace_start("guardian refused", || format!("(failure={failure:?})"));
                None
            }
        }
    }
}
