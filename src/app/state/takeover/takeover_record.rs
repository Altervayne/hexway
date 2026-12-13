//! The restore record while Hexway holds the taskbar, on the UI side: its
//! folder is watched from the take to every give-back, and a record deleted,
//! or its folder, is written again at once. A watch that cannot start, or
//! ended twice, leaves the written-again look to each second, so the record
//! is never left unwatched.

// -- Crate Imports --
use super::super::AppState;
use crate::app::takeover::{EndStep, HELD, RecordWatch, ShellHands, record_gone};
use crate::platform::SystemEvent;

impl AppState {
    /// Watch the record's folder for the hold just taken.
    pub(super) fn start_record_watch(&mut self) {
        let watch = self.arm_record_watch();
        self.takeover.record_watch.begin(watch);
    }

    /// Arm a watch of the record's folder, said on stderr when it cannot.
    fn arm_record_watch(&mut self) -> Option<RecordWatch> {
        let folder = self.takeover.record.as_ref().and_then(|record| record.path().parent())?;
        let poster = self.host.handle().worker_poster();
        let wake = move || {
            let _ = poster.post_signal(SystemEvent::RecordFolderChanged);
        };
        match RecordWatch::start(folder, wake) {
            Ok(watch) => Some(watch),
            Err(error) => {
                eprintln!("hexway: the note about Windows' taskbar cannot be watched ({error}), so it is looked at each second");
                None
            }
        }
    }

    /// The record's folder changed, or its watch ended: while the hold
    /// stands, a record deleted is written again, and an ended watch is
    /// armed once more.
    pub(in crate::app::state) fn on_record_folder_changed(&mut self) {
        if !self.takeover.phase.holds() || !HELD.holds() {
            return;
        }
        self.rewrite_deleted_record();
        match self.takeover.record_watch.on_wake() {
            Some(EndStep::Rearm) => {
                let watch = self.arm_record_watch();
                self.takeover.record_watch.rearmed(watch);
            }
            Some(EndStep::FallBack) => {
                eprintln!("hexway: the note about Windows' taskbar can no longer be watched, so it is looked at each second");
            }
            None => {}
        }
    }

    /// The record was deleted mid-hold: it is written again.
    pub(super) fn rewrite_deleted_record(&mut self) {
        let gone = self.takeover.record.as_ref().is_some_and(|record| record_gone(record.path()));
        if let (true, Some(hold)) = (gone, self.takeover.hold) {
            eprintln!("hexway: the note about Windows' taskbar was deleted, so it is written again");
            let installation = self.takeover.installation.clone().unwrap_or_default();
            if let Some(record) = self.takeover.record.as_mut() {
                record.read(&installation);
            }
            if !self.write_hold(&hold) {
                eprintln!("hexway: the note about Windows' taskbar could not be written again");
            }
        }
    }
}
