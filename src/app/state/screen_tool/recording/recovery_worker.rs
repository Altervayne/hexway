//! Saving the recordings a crash cut short, off the UI thread: once the app
//! has started, one worker looks in the Videos folder's recordings folder,
//! by its name in every language Hexway speaks (a recording made in another
//! language left its partial there), and in the chosen folder, one that is refused now
//! included, sweeping the export partials an edit left there too, then wakes
//! the UI thread. A folder that hangs, on a network drive, holds up only the
//! worker. The chip names the newest file saved; the worker goes once it
//! answered.

// -- Std Imports --
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::snap_output::recordings_folder_name;
use super::recovery::recover_folders;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::config::past_record_folder;
use crate::locale::{Catalog, offered_languages};
use crate::platform::{SystemEvent, enumerate_monitors, existing_recordings_folder};
use crate::ui::RecordEnd;

/// Where to look: the recordings folder's names, and the chosen folder.
struct RecoveryRequest {
    names: Vec<String>,
    chosen: Option<PathBuf>,
}

/// The worker looking, and what it answered.
pub(super) struct RecoveryRun {
    /// Held so the worker lives until it answers.
    worker: RequestWorker<RecoveryRequest>,
    outcomes: OutcomeQueue<Vec<PathBuf>>,
}

impl RecoveryRun {
    /// Ask the worker to stop once its look is done, without waiting.
    pub(super) fn signal_stop(&self) {
        self.worker.signal_stop();
    }

    /// Wait for the worker until `deadline`. A look still under way then is
    /// left to the process exit: each file it saves lands by a rename, and
    /// the partials it has not reached wait for the next start.
    pub(super) fn finish_by(&mut self, deadline: Instant) {
        self.worker.finish_by(deadline);
    }
}

/// The folders to look in, each once: `videos` finds a recordings folder by
/// its name, when it is there.
fn folders_of(request: RecoveryRequest, videos: impl Fn(&str) -> Option<PathBuf>) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    for folder in request.names.iter().filter_map(|name| videos(name)).chain(request.chosen) {
        if !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    folders
}

impl AppState {
    /// Start saving the recordings a crash cut short.
    pub(in crate::app::state) fn recover_recordings(&mut self) {
        let mut names: Vec<String> = Vec::new();
        for name in offered_languages().filter_map(Catalog::bundled).map(recordings_folder_name) {
            if !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
        }
        let chosen = past_record_folder(&self.settings_app.hexsnap_settings());
        let outcomes = outcome_queue();
        let poster = self.host.handle().worker_poster();
        let notify = move || {
            if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                eprintln!("hexway: the recordings a crash cut short could not be reported: {error}");
            }
        };
        let serve = |request: RecoveryRequest, _: &AtomicBool| recover_folders(&folders_of(request, existing_recordings_folder));
        let worker = match RequestWorker::spawn("recovery", ServeOrder::InOrder, Arc::clone(&outcomes), notify, serve) {
            Ok(worker) => worker,
            Err(error) => return eprintln!("hexway: {error}; a recording a crash cut short waits for the next start"),
        };
        if worker.request(RecoveryRequest { names, chosen }) {
            self.screen_tool.lifecycle.recovery = Some(RecoveryRun { worker, outcomes });
        }
    }

    /// Take the worker's answer when it came: every file saved is noted in
    /// the history, the newest is named on the chip, and the worker goes.
    pub(super) fn drain_recovery(&mut self) {
        let Some(answer) = self.screen_tool.lifecycle.recovery.as_ref().and_then(|run| take_outcomes(&run.outcomes).pop()) else {
            return;
        };
        self.screen_tool.lifecycle.recovery = None;
        self.note_recovered(&answer);
        let Some(newest) = answer.last().cloned() else {
            return;
        };
        eprintln!("hexway: {} recording(s) a crash cut short were saved", answer.len());
        let Some(file) = newest.file_name().map(|name| name.to_string_lossy().into_owned()) else {
            return;
        };
        let monitors = enumerate_monitors().unwrap_or_default();
        let primary = monitors.iter().find(|monitor| monitor.is_primary).or(monitors.first());
        if let Some(screen) = primary.map(|monitor| monitor.bounds) {
            self.say_or_hold_recording_end(RecordEnd::Interrupted { file }, Some(newest), screen);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{RecoveryRequest, folders_of};
    use std::path::PathBuf;

    #[test]
    fn every_language_s_recordings_folder_there_and_the_chosen_one_are_each_looked_in_once() {
        let names = vec!["Screen Recordings".to_owned(), "Enregistrements".to_owned(), "Gone".to_owned()];
        let videos = |name: &str| (name != "Gone").then(|| PathBuf::from(r"C:\Videos").join(name));
        let chosen = Some(PathBuf::from(r"C:\Videos\Screen Recordings"));
        let folders = folders_of(RecoveryRequest { names, chosen }, videos);
        assert_eq!(folders, [PathBuf::from(r"C:\Videos\Screen Recordings"), PathBuf::from(r"C:\Videos\Enregistrements")]);
        let only_chosen = folders_of(RecoveryRequest { names: Vec::new(), chosen: Some(PathBuf::from(r"D:\Clips")) }, |_| None);
        assert_eq!(only_chosen, [PathBuf::from(r"D:\Clips")]);
    }
}
