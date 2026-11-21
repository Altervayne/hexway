//! Stopping the `snap-edit` worker. A quit the person answered lets every
//! job handed over finish, within the writers' deadline; a forced end
//! (Setup's End, or a quit for Setup) drops what is queued, so nothing more
//! is written, the job under way aside. The jobs handed over and not
//! answered are counted, so a quit waits for them.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::EditWorker;
use crate::app::request_worker::STOP_DEADLINE;

impl EditWorker {
    /// Whether a job handed over has not answered yet, while the worker runs.
    pub(in crate::app::state::snap_editor) fn owes(&self) -> bool {
        self.pending.get() > 0 && !self.worker.has_ended()
    }

    /// Tell the worker to stop, without waiting: once the jobs handed over
    /// are served, or, `forced`, at its next chance, the rest dropped.
    pub(in crate::app::state::snap_editor) fn signal_stop(&self, forced: bool) {
        if forced {
            self.worker.signal_stop();
            self.pending.set(0);
        } else {
            self.worker.signal_stop_after_queue();
        }
    }

    /// Wait for the worker until `deadline`. Returns whether it stopped.
    pub(in crate::app::state::snap_editor) fn finish_by(&mut self, deadline: Instant) -> bool {
        self.worker.finish_by(deadline)
    }
}

impl Drop for EditWorker {
    /// Every job handed over is served first, unless the stop was forced: a
    /// person's file is never left unwritten once asked for.
    fn drop(&mut self) {
        self.worker.signal_stop_after_queue();
        self.worker.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::{EditJob, EditRequest, EditWorker, WriteTo};
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::ImagePixels;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    /// Hand `worker` `count` writes into `scratch`.
    fn queue_writes(worker: &EditWorker, scratch: &ScratchDirectory, count: u32) {
        for editor in 0..count {
            let image = ImagePixels::new(64, 64, vec![0x40; 64 * 64 * 4]).expect("an image");
            let to = WriteTo::Beside { folder: scratch.path.clone(), stem: "shot (edited)".to_owned() };
            assert!(worker.request(EditRequest { editor, job: EditJob::Write { image, to }, entry: None }));
        }
    }

    fn written(scratch: &ScratchDirectory) -> usize {
        std::fs::read_dir(&scratch.path).expect("read").count()
    }

    #[test]
    fn a_stop_the_person_answered_serves_every_job_and_owes_until_each_answered() {
        let scratch = ScratchDirectory::new("snap_edit_stop_answered");
        let mut worker = EditWorker::start(|| {}).expect("a worker");
        queue_writes(&worker, &scratch, 3);
        assert!(worker.owes(), "three writes on their way");
        worker.signal_stop(false);
        assert!(worker.finish_by(Instant::now() + Duration::from_secs(30)), "it stopped");
        assert_eq!(written(&scratch), 3, "every write landed");
        assert_eq!(worker.answered().len(), 3);
        assert!(!worker.owes(), "each answered");
    }

    #[test]
    fn a_forced_stop_drops_the_queued_writes_and_owes_nothing_even_as_it_drops() {
        let scratch = ScratchDirectory::new("snap_edit_stop_forced");
        // The worker holds after its first answer until the stop is forced.
        let ((answered, first), (go, held)) = (mpsc::channel(), mpsc::channel::<()>());
        let worker = EditWorker::start(move || {
            let _ = answered.send(());
            let _ = held.recv();
        });
        let worker = worker.expect("a worker");
        queue_writes(&worker, &scratch, 5);
        first.recv_timeout(Duration::from_secs(30)).expect("the first write answered");
        worker.signal_stop(true);
        assert!(!worker.owes(), "nothing is waited for");
        drop(go);
        drop(worker);
        let names: Vec<String> = std::fs::read_dir(&scratch.path).expect("read").map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["shot (edited).png"], "the write under way landed whole, no partial, nothing after it");
    }
}
