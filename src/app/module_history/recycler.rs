//! The worker that sends the files of history entries to the Recycle Bin,
//! off the UI thread, where the shell's call can block. Right before a file
//! goes it is looked at again as the reader looks at it (its drive, then its
//! size, write time and id at its path): only a file still there as its
//! entry knew it is sent. One that moved, changed, went, or sits on a drive
//! not there now is kept, and so is anything the bin cannot take
//! (`recycle_file`); nothing is ever deleted for good. One ask carries every
//! file of one act, so its answer comes back whole.

// -- Std Imports --
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use super::file_probe::probe_file;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::config::module_history::{FileReference, FileState, file_state};
use crate::platform::{Recycling, recycle_file};

const WORKER_NAME: &str = "modules-history-recycle";

/// The files of one act, each with the key of its row.
pub(in crate::app) type RecycleAsk = Vec<(u64, FileReference)>;
/// Each row's key, and whether its file went to the bin.
pub(in crate::app) type RecycleAnswer = Vec<(u64, bool)>;

/// The running worker.
pub(in crate::app) struct FileRecycler {
    worker: RequestWorker<RecycleAsk>,
    answers: OutcomeQueue<RecycleAnswer>,
}

impl FileRecycler {
    /// Start the worker, in the single-threaded apartment the shell's file
    /// operation runs in; `notify` tells the UI thread an answer waits.
    pub(in crate::app) fn spawn(notify: impl Fn() + Send + 'static) -> Result<FileRecycler, WorkerSpawnError> {
        let answers = outcome_queue();
        let worker = RequestWorker::<RecycleAsk>::spawn(WORKER_NAME, ServeOrder::InOrderPromptly, Arc::clone(&answers), notify, |files, _| {
            files.into_iter().map(|(key, file)| (key, recycle(&file))).collect()
        })?;
        Ok(FileRecycler { worker, answers })
    }

    /// Ask for `files` to go to the bin. Returns false when the worker has
    /// stopped.
    pub(in crate::app) fn ask(&self, files: RecycleAsk) -> bool {
        self.worker.request(files)
    }

    /// Every answer waiting, oldest first.
    pub(in crate::app) fn answers(&self) -> Vec<RecycleAnswer> {
        take_outcomes(&self.answers)
    }

    /// Ask the worker to stop at its next chance, without waiting.
    pub(in crate::app) fn signal_stop(&self) {
        self.worker.signal_stop();
    }

    /// Whether the worker's thread has ended, so no answer will come.
    pub(in crate::app) fn has_ended(&self) -> bool {
        self.worker.has_ended()
    }

    /// Wait for the worker until `deadline`. Returns whether it stopped.
    pub(in crate::app) fn finish_by(&mut self, deadline: Instant) -> bool {
        self.worker.finish_by(deadline)
    }
}

/// Whether `file` is still the capture its entry knew, at its own path.
pub(super) fn still_the_capture(file: &FileReference) -> bool {
    file_state(file, &probe_file(file)) == FileState::Present
}

/// Send `file` to the bin when it is still the capture. Whether it went.
fn recycle(file: &FileReference) -> bool {
    if !still_the_capture(file) {
        return false;
    }
    recycle_file(&file.path) == Recycling::Recycled
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::still_the_capture;
    use crate::app::module_history::file_facts::file_facts;
    use crate::config::module_history::FileReference;
    use crate::config::scratch::ScratchDirectory;

    #[test]
    fn only_the_file_the_entry_knew_at_its_own_path_may_go() {
        let scratch = ScratchDirectory::new("module_history_recycle_check");
        let path = scratch.write("Screenshot.png", b"\x89PNG pixels");
        let kept = file_facts(&path);
        assert!(still_the_capture(&kept), "there as captured");
        assert!(!still_the_capture(&FileReference { size: kept.size + 1, ..kept.clone() }), "another size: changed");
        assert!(!still_the_capture(&FileReference { written: kept.written + 1, ..kept.clone() }), "another write time: changed");
        if let Some(id) = kept.file_id {
            let mut other = id;
            other.id[0] ^= 0xFF;
            assert!(!still_the_capture(&FileReference { file_id: Some(other), ..kept.clone() }), "another file under the same name");
        }
        std::fs::write(&path, b"\x89PNG other pixels, longer").expect("rewritten");
        assert!(!still_the_capture(&kept), "written to since: changed");
        let moved = scratch.path.join("Moved.png");
        std::fs::rename(&path, &moved).expect("moved");
        let left_behind = FileReference { path: path.clone(), ..file_facts(&moved) };
        assert!(!still_the_capture(&left_behind), "moved away: nothing at its path");
        std::fs::remove_file(&moved).expect("removed");
        assert!(!still_the_capture(&kept), "missing");
    }
}
