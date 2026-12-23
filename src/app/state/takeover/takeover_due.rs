//! A give-back of Hexway's own that did not read back, finished on the
//! clock. A busy Explorer can take auto-hide late, or not answer whether it
//! did: the record then still holds the person's setting, and Hexway looks
//! again a bounded number of times, settling the record once Explorer
//! answers. The guardian, told once more, ends when the record is released;
//! a Hexway that gives up or quits before leaves the record to it. A new
//! hold ends the looks.

// -- Crate Imports --
use super::super::AppState;
use crate::app::takeover::{BY_GIVE_BACK, DueStep, GiveBackDue, HELD, Settled};
use crate::config::{RecordRead, RestoreRecord};
use crate::platform::{SettleLock, taskbar_state};

impl AppState {
    /// Have the clock finish a give-back that may not have landed. One that
    /// did ends the looks at the first.
    pub(super) fn expect_give_back(&mut self) {
        self.takeover.give_back_due = Some(GiveBackDue::begin(self.takeover.clock()));
    }

    /// A second passed: a give-back still due is looked at when its wait
    /// ended.
    pub(super) fn finish_give_back(&mut self) {
        if self.takeover.phase.holds() {
            self.takeover.give_back_due = None;
            return;
        }
        // The restore guard still gives the hold back: the record is its own.
        if HELD.stands() {
            return;
        }
        let now = self.takeover.clock();
        match self.takeover.give_back_due.as_mut().map_or(DueStep::Wait, |due| due.step(now)) {
            DueStep::Wait => return,
            DueStep::GiveUp => {
                eprintln!("hexway: Windows has not put its taskbar's auto-hide back; its note is kept for the next try");
                self.takeover.give_back_due = None;
                return;
            }
            DueStep::Look => {}
        }
        if self.record_stands() {
            if taskbar_state().is_none() {
                return;
            }
            let Some(_lock) = SettleLock::take() else {
                return;
            };
            let settled = self.settle_taskbar_record(BY_GIVE_BACK);
            if settled != Settled::HolderRuns && self.record_stands() {
                let now = self.takeover.clock();
                if let Some(due) = self.takeover.give_back_due.as_mut() {
                    due.settle_missed(now);
                }
                return;
            }
        }
        self.takeover.give_back_due = None;
        self.release_guardian();
    }

    /// Whether the record still holds a setting to put back.
    fn record_stands(&mut self) -> bool {
        let installation = self.takeover.installation.clone().unwrap_or_default();
        let read = self.takeover.record.as_mut().map(|record| record.read(&installation));
        matches!(read, Some(RecordRead::Here(RestoreRecord { hold: Some(_), .. }) | RecordRead::Newer(_)))
    }
}
