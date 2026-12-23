//! The hands that put the Windows taskbar back without the running app's own
//! tray: the restore command, a start settling a hold nobody gave back, and
//! the restore guard when Hexway ends by a panic or with the session. They
//! show the taskbar, set auto-hide and write the record, and tell every app
//! to add its icons to Explorer's tray again, since Hexway's tray thread may
//! not have handed every icon on. They never hide the taskbar or take the
//! tray.

// -- Std Imports --
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::way_back::ShellHands;
use crate::config::{Hold, LastEnd, RecordRead, RecordWriteError, RestoreFile, SetAside};
use crate::platform::{
    announce_taskbar_to_apps, pause_answering_sent, set_taskbar_state, show_windows_taskbars, taskbar_state, windows_taskbar_hidden,
};

/// Now, in seconds since 1970 UTC.
pub(in crate::app) fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

/// Say on stderr when how a hold ended could not be noted: a later settle
/// then records its own guess.
pub(in crate::app) fn say_end_not_noted(noted: Result<(), RecordWriteError>) {
    if let Err(error) = noted {
        eprintln!("hexway: how the hold of Windows' taskbar ended could not be noted: {error:?}");
    }
}

/// The record and this installation.
pub(in crate::app) struct ProcessHands {
    file: RestoreFile,
    installation: String,
}

impl ProcessHands {
    pub(in crate::app) fn new(file: RestoreFile, installation: String) -> ProcessHands {
        ProcessHands { file, installation }
    }

    pub(in crate::app) fn read_record(&mut self) -> RecordRead {
        self.file.read(&self.installation)
    }
}

impl ShellHands for ProcessHands {
    fn taskbar_state(&mut self) -> Option<u32> {
        taskbar_state()
    }

    fn set_taskbar_state(&mut self, bits: u32) {
        set_taskbar_state(bits);
    }

    fn await_release(&mut self) {}

    fn hide_taskbars(&mut self) -> bool {
        false
    }

    fn await_hidden(&mut self) -> bool {
        false
    }

    fn show_taskbars(&mut self) {
        show_windows_taskbars();
    }

    fn hide_shown_taskbars(&mut self, _explorer: u32, _by: &'static str) -> usize {
        0
    }

    fn watch_shows(&mut self) {}

    fn stop_watching_shows(&mut self) {}

    fn taskbar_hidden(&mut self) -> bool {
        windows_taskbar_hidden()
    }

    fn settle_bands(&mut self) {}

    fn take_tray(&mut self) -> bool {
        false
    }

    fn give_back_tray(&mut self) {
        announce_taskbar_to_apps();
    }

    fn start_guardian(&mut self) -> bool {
        false
    }

    fn write_hold(&mut self, _hold: &Hold) -> bool {
        false
    }

    fn note_end(&mut self, end: LastEnd) {
        say_end_not_noted(self.file.write_intended_end(&self.installation, end));
    }

    fn write_release(&mut self, end: LastEnd) -> bool {
        for _ in 0..2 {
            match self.file.write_release(&self.installation, end, unix_now()) {
                Ok(()) => return true,
                Err(RecordWriteError::ChangedOnDisk) => {
                    self.read_record();
                }
                Err(RecordWriteError::Failed(_)) => return false,
            }
        }
        false
    }

    fn set_record_aside(&mut self, kind: SetAside) {
        match self.file.set_aside(kind, unix_now()) {
            Ok(_) => eprintln!("hexway: the note about Windows' taskbar could not be used and was set aside"),
            Err(error) => eprintln!("hexway: the note about Windows' taskbar could not be set aside: {error}"),
        }
    }

    fn pause(&mut self, wait: Duration) {
        pause_answering_sent(wait);
    }
}
