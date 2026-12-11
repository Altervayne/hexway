//! The takeover from Hexway's start: the restore guard set before any hold,
//! so a panic on any thread or the session's end gives the taskbar back;
//! then, once the bars are up, a hold nobody gave back is put back from the
//! record (Task Manager's End task, a native crash, a hang, power lost), how
//! it ended is said, and the taskbar is hidden again only when the person
//! kept that on this PC and the last hold ended clean. A Windows feature
//! update since Keep asks again on a trial. The settle runs under the settle
//! lock; a start that finds another process settling or taking leaves the
//! taskbar as it is.

// -- Crate Imports --
use super::super::AppState;
use crate::app::session_end::SessionEndWork;
use crate::app::takeover::{
    BY_START, Settled, WayBack, lock_held_detail, may_take, may_take_by_itself, restore_held, restore_on_panic, settle,
    settled_detail, this_installation,
};
use crate::config::{RecordRead, RestoreFile, default_restore_path};
use crate::platform::{SettleLock, process_runs, set_session_end_action, trace_start, windows_build};
use crate::ui::LineOffer;
use crate::ui::settings_copy as copy;

impl AppState {
    /// Give the taskbar back on a panic on this thread and at the session's
    /// end, whenever Hexway holds it then.
    pub(in crate::app::state) fn guard_taskbar(&self) {
        restore_on_panic();
        set_session_end_action(SessionEndWork::RestoreTaskbar.rank(), || {
            if restore_held(WayBack::SessionEnd).is_some_and(|back| !back.put_back) {
                eprintln!("hexway: the Windows taskbar's auto-hide could not be put back before the session ended");
            }
        });
    }

    /// Read what the takeover rests on: this installation, Windows' build
    /// and the restore record's place.
    pub(in crate::app::state) fn read_takeover_facts(&mut self) {
        self.takeover.installation = this_installation();
        self.takeover.build = windows_build();
        self.takeover.record = default_restore_path().map(RestoreFile::new);
    }

    /// Settle the record, say how the last hold ended, and take the taskbar's
    /// place again when the person kept that here. The takeover's facts are
    /// read first.
    pub(in crate::app::state) fn start_takeover(&mut self) {
        trace_start("take begins", String::new);
        let Some(lock) = SettleLock::take() else {
            eprintln!("hexway: the Windows taskbar is being settled by another process, so this start leaves it as it is");
            trace_start("settle refused", || lock_held_detail(BY_START));
            return;
        };
        let settled = self.settle_taskbar_record(BY_START);
        drop(lock);
        match settled {
            Settled::ShownOnly => self.say_taskbar_line(copy::TASKBAR_UNREADABLE, None),
            Settled::Restored { checked: false } => self.say_taskbar_line(copy::TASKBAR_NOT_PUT_BACK, None),
            _ => {}
        }
        let installation = self.takeover.installation.clone().unwrap_or_default();
        let last_end = match self.takeover.record.as_mut().map(|record| record.read(&installation)) {
            Some(RecordRead::Here(record)) => record.last_end,
            _ => None,
        };
        let kept = self.screens.state.shell.kept_here(self.takeover.installation.as_deref());
        self.takeover.unclean = kept && !may_take_by_itself(last_end);
        if self.takeover.unclean {
            eprintln!("hexway: Hexway stopped without giving the Windows taskbar back; it stays until hidden again");
            self.say_taskbar_line(copy::TASKBAR_CRASHED, Some(LineOffer::HideTaskbarAgain));
            return;
        }
        if kept && !self.settings.config_file.shell_lock.any() && may_take(settled) {
            let updated = self.takeover.build.is_none() || self.screens.state.shell.kept_on_build != self.takeover.build;
            if !self.replace_taskbar(updated.then_some(true)) {
                eprintln!("hexway: the Windows taskbar could not be hidden at start, so Hexway runs beside it");
            }
        }
    }

    /// Put back a hold nobody gave back, the end recorded as unknown, `by`
    /// naming the caller for the trace. The caller holds the settle lock.
    pub(super) fn settle_taskbar_record(&mut self, by: &'static str) -> Settled {
        let installation = self.takeover.installation.clone().unwrap_or_default();
        let Some(read) = self.takeover.record.as_mut().map(|record| record.read(&installation)) else {
            return Settled::Nothing;
        };
        self.takeover.settling = true;
        let settled = settle(self, &read, WayBack::NextLaunch.last_end(), process_runs);
        self.takeover.settling = false;
        trace_start("record settled", || settled_detail(settled, by));
        settled
    }
}
