//! Following the calendar files between reads. Their folders are watched
//! only while a bar names the next event: then the agenda must follow a file
//! that changes with the panel closed. One watch per distinct folder, each
//! signalling the UI thread, which asks the worker to read again; the worker
//! reads only a file whose size or last write moved. With nothing on the bar
//! from the agenda, nothing watches. A file another program held through
//! every read is read again after a wait that doubles up to half a minute,
//! while the agenda shows, watched folder or not.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::time::Duration;

// -- Crate Imports --
use crate::app::state::AppState;
use crate::app::state::timers::CALENDAR_RETRY_TIMER;
use crate::calendar::FileState;
use crate::config::CalendarPath;
use crate::platform::{FolderWatcher, SystemEvent, WatchPurpose, WatchedChanges};

/// The first wait before a held file is read again, and the longest.
const RETRY_FIRST: Duration = Duration::from_secs(2);
const RETRY_LONGEST: Duration = Duration::from_secs(30);

/// The wait after `last`: the first one, then double, up to the longest.
pub(super) fn next_retry(last: Option<Duration>) -> Duration {
    last.map_or(RETRY_FIRST, |last| (last * 2).min(RETRY_LONGEST))
}

/// The next wait before a held file is read again: none while no file is
/// `held` or the agenda is `shown` nowhere, else the step after `last`.
pub(super) fn retry_wait(held: bool, shown: bool, last: Option<Duration>) -> Option<Duration> {
    (held && shown).then(|| next_retry(last))
}

impl AppState {
    /// Watch the folders of the files read, or stop, as the bar needs.
    pub(in crate::app::state) fn sync_agenda_watch(&mut self) {
        let wanted: Vec<PathBuf> = if self.next_event_wanted() {
            let mut folders: Vec<PathBuf> = self
                .calendar_slots()
                .iter()
                .filter_map(|path| match path {
                    CalendarPath::Read(path) => path.parent().map(Path::to_path_buf),
                    _ => None,
                })
                .collect();
            folders.sort();
            folders.dedup();
            folders
        } else {
            Vec::new()
        };
        let watched: Vec<&PathBuf> = self.workers.agenda_watch.iter().map(|(folder, _)| folder).collect();
        if watched.len() == wanted.len() && watched.iter().zip(&wanted).all(|(old, new)| *old == new) {
            return;
        }
        self.workers.agenda_watch.clear();
        for folder in wanted {
            let poster = self.host.handle().worker_poster();
            let watch = FolderWatcher::spawn(
                &folder,
                WatchedChanges::Files,
                WatchPurpose::CalendarFolder,
                move || {
                    let _ = poster.post_signal(SystemEvent::CalendarFolderChanged);
                },
                || {},
            );
            match watch {
                Ok(watch) => self.workers.agenda_watch.push((folder, watch)),
                Err(error) => eprintln!("hexway: a calendar file's folder cannot be watched: {error}"),
            }
        }
    }

    /// A watched folder changed: read the files again.
    pub(in crate::app::state) fn on_calendar_folder_changed(&mut self) {
        if self.next_event_wanted() {
            self.request_agenda();
        }
    }

    /// After a read: while a file is held by another program and the agenda
    /// shows, read again after the next wait; else stop waiting.
    pub(in crate::app::state) fn schedule_agenda_retry(&mut self) {
        let held = self
            .calendar
            .slots
            .iter()
            .any(|report| report.state == Some(FileState::InUse));
        let host = self.host.handle();
        self.calendar.retry = retry_wait(held, self.agenda_shown(), self.calendar.retry);
        let Some(wait) = self.calendar.retry else {
            host.stop_timer(CALENDAR_RETRY_TIMER);
            return;
        };
        if let Err(error) = host.start_interval_timer(CALENDAR_RETRY_TIMER, wait) {
            eprintln!("hexway: a calendar file in use cannot be tried again: {error}");
        }
    }

    /// The wait for a held file ended: read again if the agenda still shows.
    pub(in crate::app::state) fn on_agenda_retry(&mut self) {
        self.host.handle().stop_timer(CALENDAR_RETRY_TIMER);
        if self.agenda_shown() {
            self.request_agenda();
        } else {
            self.calendar.retry = None;
        }
    }
}
