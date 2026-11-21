//! The editors' outputs and the `snap-edit` worker: jobs handed on, and how
//! a quit ends them. A quit the person answered waits for every save and
//! clipboard copy already on its way, within the writers' deadline; a forced
//! end (Setup's, or a close from outside that finds an editor open, its
//! edits dropped unasked) forgets what is not written yet, so no file,
//! history entry or clipboard image follows.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::SnapEditors;
use super::super::edit_worker::{EditJob, EditRequest, EditWorker};
use super::EditorOutput;
use crate::app::quit_bound::StopBudget;

impl SnapEditors {
    /// Whether a save or clipboard copy handed on is not done: a job the
    /// worker has not answered, or a follow of the clipboard on its way.
    pub(in crate::app::state) fn owes_writes(&self) -> bool {
        self.outputs.worker.as_ref().is_some_and(EditWorker::owes) || !self.outputs.flights.is_empty()
    }

    /// Tell the worker to stop, without waiting: after what it was handed,
    /// or, `forced`, at its next chance.
    pub(in crate::app::state) fn signal_stop(&self, forced: bool) {
        if let Some(worker) = &self.outputs.worker {
            worker.signal_stop(forced);
        }
    }

    /// Wait for the worker told to stop, until the writers' deadline.
    pub(in crate::app::state) fn finish_stop(&mut self, budget: &mut StopBudget) {
        if let Some(worker) = &mut self.outputs.worker {
            if !worker.finish_by(budget.writer_deadline(Instant::now())) {
                eprintln!("hexway: the snap-edit worker did not stop before the quit's deadline");
            }
        }
    }

    /// A forced end: every output, follow and kept image goes unwritten,
    /// and the worker drops what it was handed.
    pub(in crate::app::state::snap_editor) fn forget_writes(&mut self) {
        let outputs = &mut self.outputs;
        outputs.each.clear();
        outputs.follows.clear();
        outputs.flights.clear();
        outputs.closed.clear();
        outputs.beside.clear();
        outputs.outside.borrow_mut().clear();
        self.signal_stop(true);
    }
}

impl AppState {
    /// Hand `job` to the `snap-edit` worker; a job it cannot take is lost to
    /// editor `editor`'s output.
    pub(super) fn ask_snap_edit(&mut self, editor: u32, job: EditJob) {
        let entry = self.entry_edit(editor, &job);
        if !self.request_snap_edit(EditRequest { editor, job, entry }) {
            let effect = self.snap_editors.outputs.step(editor, EditorOutput::lost);
            self.carry_out(editor, effect);
        }
    }

    /// Hand `request` to the `snap-edit` worker, started on first use.
    /// Returns whether it took it.
    pub(super) fn request_snap_edit(&mut self, request: EditRequest) -> bool {
        let outputs = &mut self.snap_editors.outputs;
        if outputs.worker.is_none() {
            match EditWorker::spawn(self.host.handle().worker_poster()) {
                Ok(worker) => outputs.worker = Some(worker),
                Err(error) => eprintln!("hexway: {error}"),
            }
        }
        let taken = outputs.worker.as_ref().is_some_and(|worker| worker.request(request));
        if !taken {
            eprintln!("hexway: the snap-edit worker stopped, so a job for the editor was not done");
            outputs.worker = None;
        }
        taken
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::super::SnapEditors;
    use super::super::super::edit_worker::{EditAnswer, EditJob, EditRequest, EditWorker, WriteTo};
    use super::super::follow_flight::{Flight, Stage};
    use super::super::follow_state::Shown;
    use super::super::plan::{EditorOutput, Facts};
    use crate::app::quit_bound::StopBudget;
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::ImagePixels;
    use crate::screen_tools::Document;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    fn image() -> ImagePixels {
        ImagePixels::new(64, 64, vec![0x40; 64 * 64 * 4]).expect("an image")
    }

    fn written(scratch: &ScratchDirectory) -> usize {
        std::fs::read_dir(&scratch.path).expect("read").count()
    }

    fn names(scratch: &ScratchDirectory) -> Vec<String> {
        let entries = std::fs::read_dir(&scratch.path).expect("read");
        entries.map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned()).collect()
    }

    /// Editors whose worker, telling `notify` of each answer, was handed
    /// `writes` saves into `scratch` and the encoding of editor 1's follow,
    /// its output under way and the follow on its way to the clipboard.
    fn writing(scratch: &ScratchDirectory, writes: u32, notify: impl Fn() + Send + 'static) -> SnapEditors {
        let mut editors = SnapEditors::default();
        let worker = EditWorker::start(notify).expect("a worker");
        for editor in 0..writes {
            let to = WriteTo::Beside { folder: scratch.path.clone(), stem: "shot (edited)".to_owned() };
            assert!(worker.request(EditRequest { editor, job: EditJob::Write { image: image(), to }, entry: None }));
        }
        assert!(worker.request(EditRequest { editor: 1, job: EditJob::Follow(image()), entry: None }));
        let outputs = &mut editors.outputs;
        outputs.worker = Some(worker);
        let facts = Facts { capture: 7, saving: true, stem: "shot".to_owned(), history: None, reopened: false };
        outputs.each.push(EditorOutput::new(1, facts));
        let document = Document::new(64, 64).expect("a document");
        let mut flight = Flight::new(1, 0, (Shown::of(&document), document.output_area()));
        flight.stage = Stage::Encoding(image());
        outputs.flights.push(flight);
        editors
    }

    #[test]
    fn a_quit_the_person_answered_finishes_every_save_and_the_copy_on_its_way() {
        let scratch = ScratchDirectory::new("snap_edit_answered_quit");
        let mut editors = writing(&scratch, 2, || {});
        assert!(editors.owes_writes(), "two saves and a copy on their way");
        editors.signal_stop(false);
        editors.finish_stop(&mut StopBudget::starting(Instant::now(), None));
        assert_eq!(written(&scratch), 2, "both saves landed");
        let answered = editors.outputs.worker.as_ref().expect("the worker").answered();
        assert!(matches!(answered.last().map(|outcome| &outcome.answer), Some(EditAnswer::Followed(Some(_)))), "the copy was encoded");
        assert!(editors.owes_writes(), "the copy has not landed: the quit still waits");
        editors.outputs.flights.clear();
        assert!(!editors.owes_writes(), "landed: nothing more is owed");
    }

    #[test]
    fn a_forced_end_of_an_edited_editor_drops_its_writes_and_owes_nothing() {
        let scratch = ScratchDirectory::new("snap_edit_forced_end");
        // The worker holds after its first answer until the end is forced.
        let ((answered, first), (go, held)) = (mpsc::channel(), mpsc::channel::<()>());
        let mut editors = writing(&scratch, 5, move || {
            let _ = answered.send(());
            let _ = held.recv();
        });
        first.recv_timeout(Duration::from_secs(30)).expect("the first save answered");
        editors.forget_writes();
        assert!(!editors.owes_writes(), "nothing is waited for");
        assert!(editors.outputs.each.is_empty() && editors.outputs.follows.is_empty(), "no output or follow goes on");
        assert!(editors.outputs.closed.is_empty() && editors.outputs.beside.is_empty(), "no clipboard image or new entry");
        drop(go);
        drop(editors);
        assert_eq!(names(&scratch), ["shot (edited).png"], "the save under way landed whole, no partial, nothing after it");
    }
}
